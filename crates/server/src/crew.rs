//! Runs the agents: starts, stops, restarts and closes them, and takes them back after a restart of the server.
//!
//! The store says which agents there should be, the machine says which there are, and this brings the two together. One
//! thing at a time happens to an agent: whoever starts, ends or closes it holds its lock.

use crate::answer::ApiError;
use crate::machine::{Machine, Watching};
use crate::{now, random, secret};
use boathouse_domain::fleet::{
    Looked, Standing, Trouble, has_lasted, look_due, terminal_name, waits_for_person,
};
use boathouse_domain::plans::Stage;
use boathouse_domain::tickets::TicketState;
use boathouse_domain::{
    AgentId, BoatId, Caller, DockId, PlaceKey, Refusal, SessionId, TokenId, printable_line,
};
use boathouse_engine::wire::{Key as SessionKey, Reference};
use boathouse_engine::{EngineError, EntryKind, Launch, Position, Role};
use boathouse_host::terminals::{End, Key, News, Session, Start, State, TerminalError, Wait};
use boathouse_protocol::{
    Agent, AgentState, AgentTerminal, Copy, OpenBoat, Person, Said, TranscriptEntry,
    TranscriptResponse, WaitingResponse, WaitsFor,
};
use boathouse_store::{AgentRecord, NewToken, Run, Store, StoreError};
use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// An engine that has not called by then never will.
const LONGEST_START: i64 = 90_000;
/// How often starts are checked for that.
const CHECK_STARTS: Duration = Duration::from_secs(5);
/// How often what holds the terminals is started again while it does not run.
const WAKE_AGAIN: Duration = Duration::from_secs(5);
/// What holds the terminals calls them lost while it is still stopping, which takes about a second.
const STOPPING: Duration = if cfg!(test) {
    Duration::from_millis(200)
} else {
    Duration::from_secs(3)
};

/// How the sessions are, as the machine told it last.
enum Sight {
    Clear(HashMap<SessionId, Session>),
    /// Nobody can tell. The words say why, once that is known.
    Lost(Option<String>),
}

impl Sight {
    fn of(&self, session: &SessionId) -> Option<&Session> {
        match self {
            Self::Clear(live) => live.get(session),
            Self::Lost(_) => None,
        }
    }
}

pub(crate) struct Crew {
    pub(crate) store: Arc<Store>,
    pub(crate) machine: Arc<dyn Machine>,
    /// Where the sessions reach this server.
    address: String,
    /// How long the check of a plan's step may take.
    pub(crate) check_limit: Duration,
    sight: Mutex<Sight>,
    /// Held by whoever starts what holds the terminals, so that it is tried once at a time.
    waking: Mutex<()>,
    busy: Mutex<HashMap<AgentId, Arc<Mutex<()>>>>,
    /// What each dockmaster was told that a boat leaves behind, so that it hears of that once.
    left_open: Mutex<HashMap<AgentId, String>>,
    /// When each dockmaster's checkout was last looked at, and whether it was told that it stays behind.
    looked: Mutex<HashMap<AgentId, (Looked, bool)>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn session_of(record: &AgentRecord) -> Option<&SessionId> {
    match &record.run {
        Run::Running { session, .. } => Some(session),
        Run::Preparing | Run::Ended { .. } | Run::Closed { .. } => None,
    }
}

fn words(error: &StoreError) -> String {
    match error {
        StoreError::Refused(refusal) => refusal.message.clone(),
        StoreError::Broken(_) => "Boathouse's store failed".to_owned(),
    }
}

impl From<TerminalError> for ApiError {
    fn from(error: TerminalError) -> Self {
        let message = error.to_string();
        match error {
            TerminalError::BadLine(_) => Self::invalid(message),
            TerminalError::NoSuchSession
            | TerminalError::AlreadyStarted
            | TerminalError::HasEnded
            | TerminalError::IsBlocked
            | TerminalError::CannotStart(_) => Refusal::conflict(message).into(),
            TerminalError::NoCore
            | TerminalError::CoreUnreachable(_)
            | TerminalError::NoAnswer
            | TerminalError::NoProgram
            | TerminalError::Refused(_)
            | TerminalError::Unintelligible(_) => Self::unavailable(message),
        }
    }
}

fn state(state: State) -> AgentState {
    match state {
        State::Unknown | State::Gone(_) => AgentState::Unknown,
        State::Idle => AgentState::Idle,
        State::Working => AgentState::Working,
        State::Done => AgentState::Done,
        State::Blocked { on, line } => AgentState::Blocked {
            on: match on {
                Wait::Permission => WaitsFor::Permission,
                Wait::Question => WaitsFor::Question,
                Wait::SignIn => WaitsFor::SignIn,
                Wait::Unsaid => WaitsFor::Unsaid,
            },
            line: printable_line(&line),
        },
        State::Error { line } => AgentState::Failed {
            line: printable_line(&line),
        },
    }
}

fn why_it_ended(end: End) -> String {
    match end {
        End::Exited(0) => "Its program ended by itself".to_owned(),
        End::Exited(code) => format!("Its program ended by itself with exit code {code}"),
        End::Killed => "Its program was ended by something other than Boathouse".to_owned(),
        End::Lost => "Its terminal was lost".to_owned(),
    }
}

impl Crew {
    /// Starts that the last server did not finish are settled here, before anyone can ask for a new one. So are checks.
    pub fn new(
        store: Arc<Store>,
        machine: Arc<dyn Machine>,
        address: String,
        check_limit: Duration,
    ) -> Arc<Self> {
        let crew = Self {
            store,
            machine,
            address,
            check_limit,
            sight: Mutex::new(Sight::Lost(None)),
            waking: Mutex::new(()),
            busy: Mutex::new(HashMap::new()),
            left_open: Mutex::new(HashMap::new()),
            looked: Mutex::new(HashMap::new()),
        };
        crew.settle_starts();
        let crew = Arc::new(crew);
        crew.resume_checks();
        crew
    }

    fn lock_of(&self, agent: &AgentId) -> Arc<Mutex<()>> {
        Arc::clone(lock(&self.busy).entry(agent.clone()).or_default())
    }

    /// Runs `work` alone on an agent, or refuses when something is going on with it.
    fn alone<T>(
        &self,
        agent: &AgentId,
        work: impl FnOnce() -> Result<T, ApiError>,
    ) -> Result<T, ApiError> {
        let mine = self.lock_of(agent);
        let _held = match mine.try_lock() {
            Ok(held) => held,
            Err(TryLockError::Poisoned(held)) => held.into_inner(),
            Err(TryLockError::WouldBlock) => {
                let message = "that agent is just being started or closed: try again shortly";
                return Err(Refusal::conflict(message).into());
            }
        };
        work()
    }

    fn view(&self, record: AgentRecord) -> Agent {
        let sight = lock(&self.sight);
        let seen = session_of(&record).and_then(|session| sight.of(session));
        let since = seen
            .and_then(|seen| seen.since_ms)
            .and_then(|ms| i64::try_from(ms).ok());
        let doing = match (seen, &*sight) {
            (Some(seen), _) => state(seen.state.clone()),
            // It goes on by itself once there are terminals again. Until then the person has to know.
            (None, Sight::Lost(Some(why))) => AgentState::Failed { line: why.clone() },
            (None, _) => AgentState::Unknown,
        };
        let (state, since) = match record.run {
            Run::Preparing => (AgentState::Starting, None),
            // A question at the first start would otherwise look like a slow one.
            Run::Running { opened: false, .. }
                if !matches!(
                    doing,
                    AgentState::Blocked { .. } | AgentState::Failed { .. }
                ) =>
            {
                (AgentState::Starting, None)
            }
            Run::Running { .. } => (doing, since),
            Run::Ended { why, at } => (AgentState::Ended { why }, Some(at)),
            Run::Closed { note, at } => (AgentState::Closed { note }, Some(at)),
        };
        Agent {
            person: record.person,
            place: record.place,
            conversation_id: record.conversation_id,
            state,
            since,
            holds: record.holds,
            copy: record.copy.map(|copy| Copy {
                path: copy.path,
                branch: copy.branch,
            }),
            created_at: record.created_at,
        }
    }

    pub fn agents(&self, place: Option<&PlaceKey>, closed: bool) -> Result<Vec<Agent>, ApiError> {
        let found = self.store.agents(place, closed)?;
        Ok(found.into_iter().map(|record| self.view(record)).collect())
    }

    /// What waits for the person, in every place.
    pub fn waiting(&self) -> Result<WaitingResponse, ApiError> {
        let mut asks = self.store.open_asks()?;
        let mut plans = self.store.plans(None, None, false)?;
        plans.retain(|plan| !matches!(plan.plan.stage, Stage::Working));
        let mut agents = self.agents(None, false)?;
        agents.retain(|agent| {
            let standing = match agent.state {
                AgentState::Starting | AgentState::Working | AgentState::Unknown => Standing::Busy,
                AgentState::Idle | AgentState::Done | AgentState::Closed { .. } => Standing::AtRest,
                AgentState::Blocked { .. }
                | AgentState::Failed { .. }
                | AgentState::Ended { .. } => Standing::Stuck,
            };
            let has_asked = asks.iter().any(|ask| ask.post.author == agent.person);
            let plan_waits = plans.iter().any(|plan| plan.skipper == agent.person);
            waits_for_person(standing, !agent.holds.is_empty(), has_asked || plan_waits)
        });
        plans.retain(|plan| matches!(plan.plan.stage, Stage::Held { .. }));
        // A skipper's question waits for its dockmaster.
        asks.retain(|ask| matches!(ask.post.author, Person::Dockmaster { .. }));
        plans.reverse();
        Ok(WaitingResponse {
            asks,
            plans,
            agents,
        })
    }

    pub fn agent(&self, agent: &AgentId) -> Result<Agent, ApiError> {
        Ok(self.view(self.store.agent(agent)?))
    }

    pub fn open_dock(self: &Arc<Self>, who: &Caller, place: &PlaceKey) -> Result<Agent, ApiError> {
        let ids = (&DockId::mint(random()), &AgentId::mint(random()));
        let (record, is_new) = self.store.open_dock(who, place, ids, now())?;
        if is_new {
            self.launch_soon(&record.id);
        }
        Ok(self.view(record))
    }

    pub fn open_boat(self: &Arc<Self>, who: &Caller, wanted: &OpenBoat) -> Result<Agent, ApiError> {
        let ids = (&BoatId::mint(random()), &AgentId::mint(random()));
        let record = self
            .store
            .open_boat(who, &wanted.place, &wanted.name, ids, now())?;
        self.launch_soon(&record.id);
        Ok(self.view(record))
    }

    /// On a thread of its own, since a working copy can take minutes and nothing waits for it.
    fn launch_soon(self: &Arc<Self>, agent: &AgentId) {
        let (crew, agent) = (Arc::clone(self), agent.clone());
        std::thread::spawn(move || {
            let mine = crew.lock_of(&agent);
            let _held = lock(&mine);
            crew.launch(&agent);
        });
    }

    /// Starts an agent that is to run. The caller holds its lock.
    fn launch(&self, agent: &AgentId) {
        if let Err(why) = self.try_launch(agent) {
            // Also when the store fails now: the next start of the server finds an agent without a session.
            let _ = self.store.agent_ended(agent, &printable_line(&why), now());
        }
    }

    fn try_launch(&self, agent: &AgentId) -> Result<(), String> {
        let store = |e: StoreError| words(&e);
        let record = self.store.agent(agent).map_err(store)?;
        if record.run != Run::Preparing {
            return Ok(());
        }
        let ready = self.machine.ready()?;
        let (role, cwd) = match &record.person {
            Person::Skipper { boat, .. } => {
                let copy = match record.copy {
                    Some(copy) => copy,
                    None => {
                        let copy = self.machine.make_copy(&record.place)?;
                        self.store.keep_copy(&boat.id, &copy, now()).map_err(|e| {
                            let gone = self.machine.remove_copy(&record.place, &copy);
                            format!("{}. {gone}", words(&e))
                        })?;
                        copy
                    }
                };
                let path = PathBuf::from(copy.path);
                (
                    Role::Skipper,
                    copy.subfolder.map_or(path.clone(), |sub| path.join(sub)),
                )
            }
            Person::Dockmaster { dock_id, .. } => (
                Role::Dockmaster,
                self.machine.dock_folder(&record.place, dock_id)?,
            ),
            Person::Human | Person::Program => return Err("Only an agent can be started".into()),
        };
        if !cwd.is_dir() {
            return Err(format!("Its folder {} is not there", cwd.display()));
        }
        self.machine.wake()?;
        let files = self.machine.unpack(ready.engine.as_ref())?;
        let secret = secret();
        let session = SessionId::mint(random());
        let mut launch = Launch {
            session: session.clone(),
            role,
            cwd: cwd.clone(),
            files,
            resume: self
                .store
                .last_reference(agent)
                .map_err(store)?
                .map(Reference),
            server: self.address.clone(),
            key: SessionKey::new(secret.clone()),
        };
        let command = match ready.engine.command(&launch) {
            // Its conversation is gone. What it was told is still in Boathouse, so it starts a new one.
            Err(EngineError::NoConversation) => {
                launch.resume = None;
                ready.engine.command(&launch)
            }
            other => other,
        }
        .map_err(|e| e.to_string())?;
        let program: Vec<String> = std::iter::once(command.program)
            .chain(command.args)
            .collect();
        let env: BTreeMap<String, String> = ready.env.into_iter().chain(command.env).collect();
        // Known to the store before it runs, so that no session is ever a stranger.
        let token = NewToken {
            id: TokenId::mint(random()),
            secret: &secret,
        };
        self.store
            .start_session(&session, agent, &token, now())
            .map_err(store)?;
        let boat = match &record.person {
            Person::Skipper { boat, .. } => Some(boat.name.as_str()),
            _ => None,
        };
        let name = terminal_name(&record.place, boat);
        let start = Start {
            name: &name,
            session: &session,
            program: &program,
            cwd: &cwd,
            env: &env,
        };
        self.machine.start(&start).map_err(|e| {
            // It may have started without saying so.
            let _ = self.machine.end(&session);
            e.to_string()
        })
    }

    /// Presses a key in an agent's terminal. Escape stops its turn.
    pub fn press(&self, agent: &AgentId, key: Key) -> Result<(), ApiError> {
        let record = self.store.agent(agent)?;
        let Some(session) = session_of(&record) else {
            return Err(Refusal::conflict("that agent does not run: restart it first").into());
        };
        Ok(self.machine.press(session, key)?)
    }

    /// Where a program on this machine finds its terminal.
    pub fn terminal(&self, agent: &AgentId) -> Result<AgentTerminal, ApiError> {
        let record = self.store.agent(agent)?;
        Ok(AgentTerminal {
            session: session_of(&record).cloned(),
            agent: self.view(record),
            socket: self.machine.socket().display().to_string(),
        })
    }

    /// What its terminal shows, also after its program ended.
    pub fn screen(&self, agent: &AgentId) -> Result<String, ApiError> {
        self.store.agent(agent)?;
        match self.store.last_session(agent)? {
            Some(session) => Ok(self.machine.screen(&session)?),
            None => Err(Refusal::conflict("that agent has no terminal yet").into()),
        }
    }

    fn end_last(&self, agent: &AgentId) -> Result<(), ApiError> {
        match self.store.last_session(agent)? {
            Some(session) => {
                self.machine.wake().map_err(ApiError::unavailable)?;
                Ok(self.machine.end(&session)?)
            }
            None => Ok(()),
        }
    }

    pub fn restart(self: &Arc<Self>, who: &Caller, agent: &AgentId) -> Result<Agent, ApiError> {
        let record = self.alone(agent, || {
            if matches!(self.store.agent(agent)?.run, Run::Closed { .. }) {
                return Ok(self.store.run_again(who, agent, now())?);
            }
            self.end_last(agent)?;
            Ok(self.store.run_again(who, agent, now())?)
        })?;
        self.launch_soon(agent);
        Ok(self.view(record))
    }

    /// Refuses once when closing a boat would cut its work off, so that its skipper can wrap up first. The same words
    /// are not said twice: whoever asks again wants it closed as it is.
    pub fn check_wrapped_up(&self, skipper: &AgentId) -> Result<(), ApiError> {
        let record = self.store.agent(skipper)?;
        let mut open: Vec<String> = Vec::new();
        for ticket in &record.holds {
            open.push(format!("it holds ticket {}", ticket.number));
        }
        if !self.store.plans(None, Some(skipper), false)?.is_empty() {
            open.push("its plan is not finished".to_owned());
        }
        // What git cannot say now, closing looks at again and keeps.
        let files = record.copy.as_ref().and_then(|copy| {
            let now = self.machine.tree(copy).ok()?;
            self.machine.changed(copy, "HEAD", &now).ok()
        });
        if let Some(files) = files.filter(|files| !files.is_empty()) {
            open.push(format!("{} of its files are not committed", files.len()));
        }
        if open.is_empty() {
            return Ok(());
        }
        let open = open.join(", ");
        let told = lock(&self.left_open).insert(skipper.clone(), open.clone());
        if told.as_ref() == Some(&open) {
            return Ok(());
        }
        Err(Refusal::conflict(format!(
            "not closed yet: {open}. Have its skipper commit and say in the ticket where it stands. Call close_boat \
             again to close it as it is"
        ))
        .into())
    }

    pub fn close(&self, who: &Caller, agent: &AgentId) -> Result<Agent, ApiError> {
        let record = self.alone(agent, || {
            let record = self.store.agent(agent)?;
            if matches!(record.run, Run::Closed { .. }) {
                return Ok(record);
            }
            self.store.check_may_close(who, agent)?;
            self.end_last(agent)?;
            let note = match (&record.person, &record.copy) {
                (Person::Dockmaster { dock_id, .. }, _) => {
                    self.machine.remove_dock_folder(&record.place, dock_id)
                }
                (_, copy) => copy
                    .as_ref()
                    .map(|copy| self.machine.remove_copy(&record.place, copy)),
            };
            Ok(self.store.close_agent(who, agent, note.as_deref(), now())?)
        })?;
        Ok(self.view(record))
    }

    pub fn transcript(
        &self,
        agent: &AgentId,
        from: Option<&str>,
    ) -> Result<TranscriptResponse, ApiError> {
        let empty = TranscriptResponse {
            entries: Vec::new(),
            next: String::new(),
            fresh: true,
        };
        self.store.agent(agent)?;
        let Some(reference) = self.store.last_reference(agent)? else {
            return Ok(empty);
        };
        let mut hasher = DefaultHasher::new();
        reference.hash(&mut hasher);
        let name = format!("{:x}", hasher.finish());
        let known = from
            .and_then(|from| from.split_once('.'))
            .filter(|(which, _)| *which == name)
            .and_then(|(_, at)| at.parse().ok());
        let ready = self.machine.ready().map_err(ApiError::unavailable)?;
        let from = Position(known.unwrap_or(0));
        let page = match ready.engine.transcript(&Reference(reference), from) {
            Ok(page) => page,
            // An engine may write nothing down before the first turn.
            Err(EngineError::NoConversation) => return Ok(empty),
            Err(e) => return Err(ApiError::unavailable(e.to_string())),
        };
        Ok(TranscriptResponse {
            entries: page.entries.into_iter().map(entry).collect(),
            next: format!("{name}.{}", page.next.0),
            fresh: known.is_none(),
        })
    }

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
    fn settle_starts(&self) {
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
    fn tell_of_stopped(&self, at: i64) -> Result<(), StoreError> {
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
    fn refresh_docks(self: &Arc<Self>, at: i64) -> Result<(), StoreError> {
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
    fn give_up_late_starts(&self, at: i64) -> Result<(), StoreError> {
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

fn entry(entry: boathouse_engine::Entry) -> TranscriptEntry {
    TranscriptEntry {
        at: entry.at,
        said: match entry.kind {
            EntryKind::Told { text } => Said::Told { text },
            EntryKind::Said { text } => Said::Said { text },
            EntryKind::Thought { text } => Said::Thought { text },
            EntryKind::Called {
                call,
                tool,
                arguments,
            } => Said::Called {
                call,
                tool,
                arguments,
            },
            EntryKind::Returned { call, text, failed } => Said::Returned { call, text, failed },
            EntryKind::Shortened { summary } => Said::Shortened { summary },
            EntryKind::Failed { text } => Said::Failed { text },
        },
    }
}

#[cfg(test)]
#[path = "crew_tests.rs"]
mod tests;
