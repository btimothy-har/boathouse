//! Follows the sessions: hears how they are, gives up starts that take too long, says who stopped, and keeps the
//! Dockmasters' checkouts current.

use super::{Crew, Sight, lock, session_of, why_it_ended};
use crate::machine::Watching;
use crate::now;
use boathouse_domain::fleet::{Looked, Standing, Trouble, has_lasted, look_due, waits_for_person};
use boathouse_domain::plans::Stage;
use boathouse_domain::tickets::TicketState;
use boathouse_domain::{AgentId, Caller, SessionId, printable_line};
use boathouse_host::terminals::{End, News, Session, State};
use boathouse_protocol::Person;
use boathouse_store::{AgentRecord, Run, StoreError};
use std::collections::HashMap;
use std::sync::{Arc, TryLockError};
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// An engine that has not called by then never will.
pub(super) const LONGEST_START: i64 = 90_000;
/// How often starts are checked for that.
const CHECK_STARTS: Duration = Duration::from_secs(5);
/// How often what holds the terminals is started again while it does not run.
const WAKE_AGAIN: Duration = Duration::from_secs(5);
/// What holds the terminals calls them lost while it is still stopping, which takes about a second.
pub(super) const STOPPING: Duration = if cfg!(test) {
    Duration::from_millis(200)
} else {
    Duration::from_secs(3)
};

impl Crew {
    /// Follows the sessions until `stopping`.
    pub fn follow(self: &Arc<Self>, stopping: &watch::Receiver<bool>) {
        let mut watching: Watching = self.machine.watch();
        let mut checked = Instant::now();
        // When the terminals' holder was last started, for as long as it is lost.
        let mut woken: Option<Instant> = None;
        let mut is_lost = false;
        while !*stopping.borrow() {
            if let Some(news) = watching(Duration::from_millis(500)) {
                match news {
                    News::Lost => (is_lost, woken) = (true, None),
                    News::All(_) => is_lost = false,
                    News::One(_) => {}
                }
                // A store that fails now is asked again with the next news.
                let _ = self.hear(news);
            }
            if is_lost && woken.is_none_or(|at| at.elapsed() >= WAKE_AGAIN) {
                woken = Some(Instant::now());
                self.wake_soon();
            }
            if checked.elapsed() >= CHECK_STARTS {
                checked = Instant::now();
                let _ = self.give_up_late_starts(now());
                let _ = self.tell_of_stopped(now());
                let _ = self.refresh_docks(now());
            }
        }
    }

    /// Starts what holds the terminals for the agents that should run. Without such an agent it is left as it is: a
    /// person may have stopped it on purpose.
    fn wake_soon(self: &Arc<Self>) {
        let crew = Arc::clone(self);
        // On a thread of its own, since the person's shell and the start itself can take a while.
        std::thread::spawn(move || {
            let _held = match crew.waking.try_lock() {
                Ok(held) => held,
                Err(TryLockError::Poisoned(held)) => held.into_inner(),
                Err(TryLockError::WouldBlock) => return,
            };
            let records = crew.store.agents(None, false).unwrap_or_default();
            if !records.iter().any(|record| session_of(record).is_some()) {
                return;
            }
            let why = crew.machine.wake().err().map(|why| printable_line(&why));
            {
                let mut sight = lock(&crew.sight);
                match &mut *sight {
                    Sight::Lost(known) if *known != why => *known = why,
                    _ => return,
                }
            }
            let _ = crew.announce_all();
        });
    }

    /// Agents that were being started when the last server stopped.
    pub(super) fn settle_starts(&self) {
        for record in self.store.agents(None, false).unwrap_or_default() {
            if record.run == Run::Preparing {
                let why = "The server stopped while it was being started. Restart it";
                let _ = self.store.agent_ended(&record.id, why, now());
            }
        }
    }

    fn hear(self: &Arc<Self>, news: News) -> Result<(), StoreError> {
        match news {
            News::Lost => {
                *lock(&self.sight) = Sight::Lost(None);
                self.announce_all()
            }
            News::One(session) => {
                if let Sight::Clear(live) = &mut *lock(&self.sight) {
                    live.insert(session.id.clone(), session.clone());
                }
                let records = self.store.agents(None, false)?;
                let of_it = records.iter().find(|r| session_of(r) == Some(&session.id));
                match (of_it, &session.state) {
                    (Some(record), State::Gone(end)) => {
                        // Acting at once would start the agent in what is just stopping, and fail. If that is gone by
                        // then, the agent goes on with the next `All`.
                        let pause = if *end == End::Lost {
                            STOPPING
                        } else {
                            Duration::ZERO
                        };
                        self.look_after_soon(&record.id, session.id, pause);
                    }
                    (Some(record), state) => {
                        if *state == State::Working {
                            self.store.agent_works(&record.id)?;
                        }
                        self.store.agent_changed(&record.id, now())?;
                    }
                    (None, _) => {}
                }
                Ok(())
            }
            News::All(sessions) => {
                let live: HashMap<_, _> = sessions.into_iter().map(|s| (s.id.clone(), s)).collect();
                *lock(&self.sight) = Sight::Clear(live.clone());
                let records = self.store.agents(None, false)?;
                for record in &records {
                    if let Some(session) = session_of(record)
                        && live
                            .get(session)
                            .is_none_or(|s| matches!(s.state, State::Gone(_)))
                    {
                        self.look_after_soon(&record.id, session.clone(), Duration::ZERO);
                    }
                }
                self.end_strangers(&live, &records);
                self.announce_all()
            }
        }
    }

    fn announce_all(&self) -> Result<(), StoreError> {
        for record in self.store.agents(None, false)? {
            if session_of(&record).is_some() {
                self.store.agent_changed(&record.id, now())?;
            }
        }
        Ok(())
    }

    /// Ends programs that still run although the store ended their session, because the server stopped in between.
    fn end_strangers(&self, live: &HashMap<SessionId, Session>, records: &[AgentRecord]) {
        for session in live.values() {
            let wanted = records.iter().any(|r| session_of(r) == Some(&session.id));
            if !wanted
                && !matches!(session.state, State::Gone(_))
                && matches!(self.store.is_session_open(&session.id), Ok(false))
            {
                let _ = self.machine.end(&session.id);
            }
        }
    }

    fn look_after_soon(self: &Arc<Self>, agent: &AgentId, session: SessionId, pause: Duration) {
        let (crew, agent) = (Arc::clone(self), agent.clone());
        std::thread::spawn(move || {
            std::thread::sleep(pause);
            let mine = crew.lock_of(&agent);
            let _held = lock(&mine);
            crew.look_after(&agent, &session);
        });
    }

    /// Deals with a session that seems to be gone. The caller holds the agent's lock, and what was heard may be older
    /// than what the last one with it did, so both sides are asked again.
    fn look_after(&self, agent: &AgentId, session: &SessionId) {
        let Ok(record) = self.store.agent(agent) else {
            return;
        };
        if session_of(&record) != Some(session) {
            return;
        }
        let Ok(there) = self.machine.list() else {
            return;
        };
        match there
            .into_iter()
            .find(|s| s.id == *session)
            .map(|s| s.state)
        {
            Some(State::Gone(end @ (End::Exited(_) | End::Killed))) => {
                // An engine that gives up says why there and nowhere else.
                let last = match end {
                    End::Exited(0) => String::new(),
                    _ => self.last_line(session),
                };
                let why = printable_line(&format!("{}{last}", why_it_ended(end)));
                let _ = self.store.agent_ended(agent, &why, now());
            }
            // The machine or what holds the terminals was restarted. The agent did nothing wrong, so it goes on.
            None | Some(State::Gone(End::Lost)) => {
                let _ = self.machine.end(session);
                if self.store.run_again(&Caller::Human, agent, now()).is_ok() {
                    self.launch(agent);
                }
            }
            Some(_) => {}
        }
    }

    /// Tells each dockmaster of its skippers that do not go on. One that ended was told of when it did.
    pub(super) fn tell_of_stopped(&self, at: i64) -> Result<(), StoreError> {
        for record in self.store.agents(None, false)? {
            let seen =
                session_of(&record).and_then(|session| lock(&self.sight).of(session).cloned());
            let (Person::Skipper { .. }, Some(seen)) = (&record.person, seen) else {
                continue;
            };
            let since = seen.since_ms.and_then(|ms| i64::try_from(ms).ok());
            if !has_lasted(since, at) {
                continue;
            }
            let (trouble, line) = match seen.state {
                State::Unknown | State::Gone(_) => continue,
                State::Working => {
                    self.store.agent_works(&record.id)?;
                    continue;
                }
                State::Blocked { line, .. } => (Trouble::Waits, line),
                State::Error { line } => (Trouble::Failed, line),
                State::Idle | State::Done => {
                    if !self.sits_idle(&record)? {
                        continue;
                    }
                    (Trouble::Idle, String::new())
                }
            };
            self.store
                .skipper_stopped(&record.id, trouble, &printable_line(&line), at)?;
        }
        Ok(())
    }

    /// Since when an agent has been at rest. An engine is not while a subagent of its own runs.
    fn rests(&self, session: &SessionId) -> Option<Option<i64>> {
        let sight = lock(&self.sight);
        let seen = sight.of(session)?;
        let since = seen.since_ms.and_then(|ms| i64::try_from(ms).ok());
        matches!(seen.state, State::Idle | State::Done).then_some(since)
    }

    /// Brings the checkouts of dockmasters up to date between their turns.
    pub(super) fn refresh_docks(self: &Arc<Self>, at: i64) -> Result<(), StoreError> {
        for record in self.store.agents(None, false)? {
            let (Person::Dockmaster { dock_id, .. }, Some(session)) =
                (&record.person, session_of(&record))
            else {
                continue;
            };
            let Some(rests_since) = self.rests(session) else {
                continue;
            };
            {
                let mut looked = lock(&self.looked);
                let last = looked.get(&record.id).copied();
                if !look_due(last.map(|(last, _)| last), rests_since, at) {
                    continue;
                }
                let told = last.is_some_and(|(_, told)| told);
                looked.insert(record.id.clone(), (Looked { at, rests_since }, told));
            }
            let (crew, session, dock) = (Arc::clone(self), session.clone(), dock_id.clone());
            // On a thread of its own, since the remote may take its time.
            std::thread::spawn(move || {
                let still_rests = || crew.rests(&session) == Some(rests_since);
                let done = crew
                    .machine
                    .refresh_dock_folder(&record.place, &dock, &still_rests);
                // A remote that cannot be reached now is asked again the next time.
                let Ok(left) = done else { return };
                let told = lock(&crew.looked)
                    .get_mut(&record.id)
                    .is_some_and(|(_, told)| std::mem::replace(told, left.is_some()));
                if let Some(left) = left.filter(|_| !told) {
                    let _ = crew.store.folder_left_behind(&record.id, left, now());
                }
            });
        }
        Ok(())
    }

    /// Whether a skipper at rest still has a ticket to work on, and waits for nothing that comes by itself.
    fn sits_idle(&self, record: &AgentRecord) -> Result<bool, StoreError> {
        let mut holds = record.holds.iter();
        let works = holds.any(|ticket| ticket.state == TicketState::Claimed);
        if !works || !matches!(record.run, Run::Running { opened: true, .. }) {
            return Ok(false);
        }
        let asks = self.store.open_asks()?;
        let plans = self.store.plans(None, Some(&record.id), false)?;
        let waits = asks.iter().any(|ask| ask.post.author == record.person)
            || plans.iter().any(|plan| plan.plan.stage != Stage::Working);
        Ok(waits_for_person(Standing::AtRest, works, waits))
    }

    /// The end of a sentence about why something ended.
    fn last_line(&self, session: &SessionId) -> String {
        let screen = self.machine.screen(session).unwrap_or_default();
        let last = screen.lines().rev().find(|line| !line.trim().is_empty());
        last.map_or(String::new(), |line| {
            let line: String = line.trim().chars().take(200).collect();
            format!(". The last line it showed: {line}")
        })
    }

    /// Ends starts whose engine never called. One that waits for the person at its terminal gets the time it needs.
    pub(super) fn give_up_late_starts(&self, at: i64) -> Result<(), StoreError> {
        for record in self.store.agents(None, false)? {
            let Run::Running {
                session,
                started_at,
                opened: false,
            } = &record.run
            else {
                continue;
            };
            let waits = lock(&self.sight)
                .of(session)
                .is_some_and(|s| matches!(s.state, State::Blocked { .. }));
            if waits || at - started_at < LONGEST_START {
                continue;
            }
            let _ = self.alone(&record.id, || {
                let current = self.store.agent(&record.id)?;
                if current.run == record.run {
                    let last = self.last_line(session);
                    self.machine.end(session)?;
                    let why = format!("Its engine started and never called{last}");
                    self.store
                        .agent_ended(&record.id, &printable_line(&why), at)?;
                }
                Ok(())
            });
        }
        Ok(())
    }
}
