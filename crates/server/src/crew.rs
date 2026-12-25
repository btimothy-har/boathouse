//! Runs the agents: starts, stops, restarts and closes them. `follow` hears how they are.
//!
//! The store says which agents there should be, the machine says which there are, and this brings the two together. One
//! thing at a time happens to an agent: whoever starts, ends or closes it holds its lock.

mod follow;

use crate::answer::ApiError;
use crate::engines::{Runs, Work};
use crate::machine::Machine;
use crate::{now, random, secret};
use hopper_domain::fleet::{JobLevel, Looked, Standing, Status, terminal_name, waits_for_person};
use hopper_domain::plans::Stage;
use hopper_domain::reminders::Reminders;
use hopper_domain::{
    AgentId, Caller, FloorId, JobId, Refusal, SessionId, TokenId, WorksiteKey, printable_line,
};
use hopper_engine::wire::{Key as SessionKey, Reference};
use hopper_engine::{Engine, EngineError, EntryKind, Launch, Models, Position, Role};
use hopper_host::terminals::{End, Key, Session, Start, State, TerminalError, Wait};
use hopper_protocol::{
    Agent, AgentState, AgentTerminal, Copy, EngineState, ModelsOffered, OpenJob, Person, Said,
    TranscriptEntry, TranscriptResponse, WaitingResponse, WaitsFor,
};
use hopper_store::{AgentRecord, NewToken, Run, Store, StoreError};
use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread;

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
    sight: Mutex<Sight>,
    /// Held by whoever starts what holds the terminals, so that it is tried once at a time.
    waking: Mutex<()>,
    busy: Mutex<HashMap<AgentId, Arc<Mutex<()>>>>,
    /// What each foreman was told that a job leaves behind, so that it hears of that once.
    left_open: Mutex<HashMap<AgentId, String>>,
    /// When each foreman's checkout was last looked at, and whether it was told that it stays behind.
    looked: Mutex<HashMap<AgentId, (Looked, bool)>>,
    /// What waits for each foreman. A server that starts again counts from its start.
    reminders: Mutex<HashMap<AgentId, Reminders>>,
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
        StoreError::Broken(_) => "Hopper's store failed".to_owned(),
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
        End::Killed => "Its program was ended by something other than Hopper".to_owned(),
        End::Lost => "Its terminal was lost".to_owned(),
    }
}

impl Crew {
    /// Starts that the last server did not finish are settled here, before anyone can ask for a new one. So are checks.
    pub fn new(store: Arc<Store>, machine: Arc<dyn Machine>, address: String) -> Arc<Self> {
        let crew = Self {
            store,
            machine,
            address,
            sight: Mutex::new(Sight::Lost(None)),
            waking: Mutex::new(()),
            busy: Mutex::new(HashMap::new()),
            left_open: Mutex::new(HashMap::new()),
            looked: Mutex::new(HashMap::new()),
            reminders: Mutex::new(HashMap::new()),
        };
        // The first engine is the one there was before a session had a name for it. When this fails, so does whatever
        // needs that name, and says so.
        let _ = crew.store.name_engine(&crew.machine.first_engine());
        crew.settle_starts();
        let crew = Arc::new(crew);
        crew.resume_checks();
        crew
    }

    /// Whether each engine can work now, asked of all of them at once.
    pub fn engines(&self) -> Vec<EngineState> {
        let look = |name: String| {
            let ready = self.machine.engine(&name);
            let installed = match &ready {
                Ok(ready) => ready.engine.installed().map_err(|e| e.to_string()),
                Err(why) => Err(why.clone()),
            };
            let offers = ready.ok().map(|ready| {
                let can = ready.engine.can();
                // One that cannot work has said why already.
                let models = match installed {
                    Ok(_) => ready.engine.models().map_err(|why| why.to_string()),
                    Err(_) => Ok(Vec::new()),
                };
                ModelsOffered {
                    models_problem: models.as_ref().err().cloned(),
                    models: models.unwrap_or_default(),
                    efforts: can.efforts.iter().map(|&word| word.to_owned()).collect(),
                    subagent_model: can.subagent_model,
                    subagent_effort: can.subagent_effort,
                }
            });
            EngineState {
                name,
                version: installed.clone().ok(),
                problem: installed.err(),
                offers,
            }
        };
        thread::scope(|scope| {
            let asked = self.machine.engines().into_iter();
            let asked: Vec<_> = asked.map(|name| scope.spawn(move || look(name))).collect();
            let answers = asked.into_iter().map(|one| one.join().expect("no panic"));
            answers.collect()
        })
    }

    /// What an agent and its subagents are to work with. The error is for the person, who may have written the file.
    pub(crate) fn models(
        &self,
        worksite: &WorksiteKey,
        (name, engine): (&str, &dyn Engine),
        runs: Runs,
    ) -> Result<Models, String> {
        let known = engine.can().efforts;
        let look = |runs| {
            let set = self.machine.model_for(worksite, name, runs);
            match &set.effort {
                Some(effort) if !known.contains(&effort.as_str()) => Err(format!(
                    "The settings name an effort that {name} does not have. Choose one of {}",
                    known.join(", ")
                )),
                _ => Ok(set),
            }
        };
        Ok(Models {
            own: look(runs)?,
            subagents: look(Runs::Subagents)?,
        })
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
            Run::Running {
                opened: false,
                started_at,
                ..
            } if !matches!(
                doing,
                AgentState::Blocked { .. } | AgentState::Failed { .. }
            ) =>
            {
                (AgentState::Starting, Some(started_at))
            }
            Run::Running { .. } => (doing, since),
            Run::Ended { why, at } => (AgentState::Ended { why }, Some(at)),
            Run::Closed { note, at } => (AgentState::Closed { note }, Some(at)),
        };
        Agent {
            person: record.person,
            worksite: record.worksite,
            conversation_id: record.conversation_id,
            state,
            since,
            holds: record.holds,
            copy: record.copy.map(|copy| Copy {
                path: copy.path,
                branch: copy.branch,
            }),
            level: record.level,
        }
    }

    pub fn agents(
        &self,
        worksite: Option<&WorksiteKey>,
        closed: bool,
    ) -> Result<Vec<Agent>, ApiError> {
        let found = self.store.agents(worksite, closed)?;
        Ok(found.into_iter().map(|record| self.view(record)).collect())
    }

    /// The open jobs of a worksite, and how each is.
    pub fn jobs(&self, worksite: &WorksiteKey) -> Result<Vec<(Agent, Status)>, ApiError> {
        let mut found = self.store.agents(Some(worksite), false)?;
        found.retain(|record| matches!(record.person, Person::Operator { .. }));
        let jobs = found.into_iter().map(|record| {
            let status = self.status(&record);
            (self.view(record), status)
        });
        Ok(jobs.collect())
    }

    fn status(&self, record: &AgentRecord) -> Status {
        let (session, opened) = match &record.run {
            Run::Preparing => return Status::Starting,
            Run::Ended { .. } | Run::Closed { .. } => return Status::Ended,
            Run::Running {
                session, opened, ..
            } => (session, *opened),
        };
        match (&*lock(&self.sight), opened) {
            (Sight::Lost(_), _) => Status::Unseen,
            (Sight::Clear(live), opened) => match live.get(session).map(|seen| &seen.state) {
                Some(State::Blocked { .. }) => Status::Blocked,
                Some(State::Error { .. }) => Status::Error,
                _ if !opened => Status::Starting,
                Some(State::Working) => Status::Working,
                Some(State::Idle | State::Done) => Status::Idle,
                Some(State::Unknown | State::Gone(_)) | None => Status::Unseen,
            },
        }
    }

    /// What waits for the person, in every worksite.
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
            let plan_waits = plans.iter().any(|plan| plan.operator == agent.person);
            waits_for_person(standing, !agent.holds.is_empty(), has_asked || plan_waits)
        });
        plans.retain(|plan| matches!(plan.plan.stage, Stage::Held { .. }));
        // An operator's question waits for its foreman.
        asks.retain(|ask| matches!(ask.post.author, Person::Foreman { .. }));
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

    pub fn open_floor(
        self: &Arc<Self>,
        who: &Caller,
        worksite: &WorksiteKey,
    ) -> Result<Agent, ApiError> {
        let ids = (&FloorId::mint(random()), &AgentId::mint(random()));
        let (record, is_new) = self.store.open_floor(who, worksite, ids, now())?;
        if is_new {
            self.launch_soon(&record.id);
        }
        Ok(self.view(record))
    }

    pub fn open_job(self: &Arc<Self>, who: &Caller, wanted: &OpenJob) -> Result<Agent, ApiError> {
        let ids = (&JobId::mint(random()), &AgentId::mint(random()));
        let level = wanted.level.unwrap_or(JobLevel::Default);
        let record =
            self.store
                .open_job(who, &wanted.worksite, (&wanted.name, level), ids, now())?;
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
        // Only the engine that had its conversation can go on with it, whatever was set since.
        let last = self.store.last_talk(agent).map_err(store)?;
        let work = match &record.person {
            Person::Operator { .. } => Work::Operator,
            _ => Work::Foreman,
        };
        let engine = match &last {
            Some(last) => last.engine.clone(),
            None => self.machine.engine_for(&record.worksite, work),
        };
        let ready = self.machine.engine(&engine)?.check()?;
        let runs = match record.level {
            Some(level) => Runs::Job(level),
            None => Runs::Foreman,
        };
        // Read afresh at each start, so what the person set meanwhile counts from then on.
        let models = self.models(&record.worksite, (&engine, ready.engine.as_ref()), runs)?;
        let (role, cwd) = match &record.person {
            Person::Operator { job, .. } => {
                let copy = match record.copy {
                    Some(copy) => copy,
                    None => {
                        let copy = self.machine.make_copy(&record.worksite)?;
                        self.store.keep_copy(&job.id, &copy, now()).map_err(|e| {
                            let gone = self.machine.remove_copy(&record.worksite, &copy);
                            format!("{}. {gone}", words(&e))
                        })?;
                        self.note_copy(&record.worksite, &job.id, &copy);
                        copy
                    }
                };
                let path = PathBuf::from(copy.path);
                (
                    Role::Operator,
                    copy.subfolder.map_or(path.clone(), |sub| path.join(sub)),
                )
            }
            Person::Foreman { floor_id, .. } => (
                Role::Foreman,
                self.machine.floor_folder(&record.worksite, floor_id)?,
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
            resume: last.as_ref().map(|last| Reference(last.reference.clone())),
            server: self.address.clone(),
            key: SessionKey::new(secret.clone()),
            models,
        };
        let command = match ready.engine.command(&launch) {
            // Its conversation is gone. What it was told is still in Hopper, so it starts a new one.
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
        let mut env: BTreeMap<String, String> = ready.env.into_iter().chain(command.env).collect();
        let job = match &record.person {
            Person::Operator { job, .. } => Some(job),
            _ => None,
        };
        let count = env.get("GIT_CONFIG_COUNT").map(String::as_str);
        let recording = self.recording(&record.worksite, job.map(|job| &job.id), &session, count);
        env.extend(recording);
        // Known to the store before it runs, so that no session is ever a stranger.
        let token = NewToken {
            id: TokenId::mint(random()),
            secret: &secret,
        };
        self.store
            .start_session(&session, agent, &engine, &token, now())
            .map_err(store)?;
        let name = terminal_name(&record.worksite, job.map(|job| job.name.as_str()));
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

    /// Refuses once when closing a job would cut its work off, so that its operator can wrap up first. The same words
    /// are not said twice: whoever asks again wants it closed as it is.
    pub fn check_wrapped_up(&self, operator: &AgentId) -> Result<(), ApiError> {
        let record = self.store.agent(operator)?;
        let mut open: Vec<String> = Vec::new();
        for ticket in &record.holds {
            open.push(format!("it holds ticket {}", ticket.number));
        }
        if !self.store.plans(None, Some(operator), false)?.is_empty() {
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
        let told = lock(&self.left_open).insert(operator.clone(), open.clone());
        if told.as_ref() == Some(&open) {
            return Ok(());
        }
        Err(Refusal::conflict(format!(
            "not closed yet: {open}. Have its operator commit and say in the ticket where it stands. Call close_job \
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
                (Person::Foreman { floor_id, .. }, _) => {
                    self.close_floor_folder(&record.worksite, floor_id)
                }
                (Person::Operator { job, .. }, Some(copy)) => {
                    Some(self.close_copy(&record.worksite, &job.id, copy))
                }
                _ => None,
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
        let Some(last) = self.store.last_talk(agent)? else {
            return Ok(empty);
        };
        let mut hasher = DefaultHasher::new();
        last.reference.hash(&mut hasher);
        let name = format!("{:x}", hasher.finish());
        let known = from
            .and_then(|from| from.split_once('.'))
            .filter(|(which, _)| *which == name)
            .and_then(|(_, at)| at.parse().ok());
        let ready = self.machine.engine(&last.engine);
        let ready = ready.map_err(ApiError::unavailable)?;
        let from = Position(known.unwrap_or(0));
        let page = match ready.engine.transcript(&Reference(last.reference), from) {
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
}

fn entry(entry: hopper_engine::Entry) -> TranscriptEntry {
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
