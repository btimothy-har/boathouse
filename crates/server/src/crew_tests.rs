//! The crew on a machine that is only in memory. Real terminals and real git have their tests in the host's crate.

use super::follow::STOPPING;
use super::*;
use crate::machine::{Ready, Watching};
use hopper_domain::fleet::JobLevel;
use hopper_domain::fleet::{LOOK_EVERY_MS, LeftBehind, Unsaved};
use hopper_domain::leftovers::{Thing, Touch};
use hopper_domain::plans::{Change, NewStep, StepKind, Used};
use hopper_domain::tickets::CloseReason;
use hopper_engine::{
    Answered, Can, Command, Engine, Entry, File, ModelChoice, OfferedModel, Once, Page,
};
use hopper_host::git::{Cleared, Removed};
use hopper_host::terminals::News;
use hopper_protocol::{ActOnPlan, ActOnTicket, AddWorksite, FileTicket, TicketAction, WritePost};
use hopper_store::CopyRecord;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use std::time::Instant;
use tokio::sync::watch;

#[path = "checks_tests.rs"]
mod checks;
#[path = "engines_tests.rs"]
mod engines;
#[path = "leftovers_tests.rs"]
mod leftovers;
#[path = "summaries_tests.rs"]
mod summaries;

const LIMIT: Duration = Duration::from_secs(77);

/// What every question to the engine takes here.
fn used() -> Used {
    Used {
        model: "m".into(),
        input: 100,
        output: 10,
        cache_read: 0,
        cache_write: 0,
    }
}

/// Knows one conversation, `talk`, with two entries.
struct Scripted(Arc<Pretend>, String);

impl Engine for Scripted {
    fn can(&self) -> Can {
        Can {
            deliver_while_busy: true,
            guards: true,
            tell_subagents_apart: true,
            efforts: &["little", "much"],
            subagent_model: true,
            subagent_effort: true,
        }
    }

    fn installed(&self) -> Result<String, EngineError> {
        match lock(&self.0.0).unusable.get(&self.1) {
            Some(why) => Err(EngineError::NotInstalled(why.clone())),
            None => Ok("1".into()),
        }
    }

    fn models(&self) -> Result<Vec<OfferedModel>, EngineError> {
        if self.1 != "first" {
            return Err(EngineError::Failed("it kept its list".into()));
        }
        Ok(vec![OfferedModel {
            name: "plain".into(),
            label: "Plain".into(),
            group: None,
            efforts: vec!["little".into()],
        }])
    }

    fn files(&self) -> Vec<File> {
        Vec::new()
    }

    fn command(&self, launch: &Launch) -> Result<Command, EngineError> {
        lock(&self.0.0).models.push(launch.models.clone());
        let resume = launch.resume.as_ref().map_or("new", |r| r.0.as_str());
        if resume == "lost" {
            return Err(EngineError::NoConversation);
        }
        lock(&self.0.0).worked.push(self.1.clone());
        Ok(Command {
            program: "engine".into(),
            args: vec![resume.to_owned()],
            env: vec![("KEY".into(), launch.key.reveal().to_owned())],
        })
    }

    fn transcript(&self, conversation: &Reference, from: Position) -> Result<Page, EngineError> {
        if conversation.0 == "unwritten" {
            return Err(EngineError::NoConversation);
        }
        let entries = ["one", "two"].map(|text| Entry {
            at: None,
            kind: EntryKind::Said {
                text: format!("{} {text}", conversation.0),
            },
        });
        let from = usize::try_from(from.0).expect("small").min(2);
        Ok(Page {
            entries: entries[from..].to_vec(),
            next: Position(2),
        })
    }

    /// Waits for an answer that a test puts there, and changes the files when the test says so.
    fn run_once(&self, once: &Once) -> Answered {
        lock(&self.0.0).asked.push(once.clone());
        lock(&self.0.0).worked.push(format!("{} checks", self.1));
        let play = until("an answer", || lock(&self.0.0).answers.pop_front());
        Answered {
            answer: play(&mut lock(&self.0.0)),
            used: vec![used()],
        }
    }
}

type Play = Box<dyn FnOnce(&mut Memory) -> Result<serde_json::Value, EngineError> + Send>;

#[derive(Default)]
struct Memory {
    /// Only what it says about models counts.
    settings: crate::Settings,
    /// What each session was to work with.
    models: Vec<Models>,
    sessions: HashMap<SessionId, Session>,
    /// What each session was started with: its arguments, its folder and its key.
    started: Vec<(Vec<String>, PathBuf, String)>,
    pressed: Vec<Key>,
    /// What each session was told about recording.
    recording: Vec<String>,
    copies: Vec<String>,
    /// What git's hooks recorded and nobody has read yet.
    recorded: Vec<Touch>,
    /// What is not in the repository any more.
    missing: Vec<Thing>,
    renamed: Option<String>,
    /// Whether the work of a job that closes has landed.
    landed: bool,
    /// What was to be cleared away, and what comes of that. It is gone when nothing is said.
    cleared: Vec<Thing>,
    clearing: VecDeque<Cleared>,
    forgotten: Vec<String>,
    /// Each time a foreman's checkout was to be brought up to date, and whether it might be moved.
    refreshed: Vec<bool>,
    left_behind: Option<LeftBehind>,
    news: VecDeque<News>,
    /// Why the next copy cannot be made.
    no_copy: Option<String>,
    unreachable: bool,
    /// Why what holds the terminals does not start, and how often it was seen to.
    no_wake: Option<String>,
    no_put_back: Option<String>,
    woken: usize,
    /// The engine that is set for each kind of work. The others are done by `first`.
    set: Vec<(Work, String)>,
    /// The engines that cannot be used, and why.
    unusable: HashMap<String, String>,
    /// The engine of each start and each check.
    worked: Vec<String>,
    /// What the engine was asked outside a session, and what it does with the next questions.
    asked: Vec<Once>,
    answers: VecDeque<Play>,
    /// How the files are, for every working copy.
    files: String,
    /// Whether the branch is part of the main one, so that git finds no change on it.
    merged: bool,
}

#[derive(Default)]
struct Pretend(Mutex<Memory>);

impl Pretend {
    fn reach(&self) -> Result<MutexGuard<'_, Memory>, TerminalError> {
        let memory = lock(&self.0);
        if memory.unreachable {
            return Err(TerminalError::CoreUnreachable("gone".into()));
        }
        Ok(memory)
    }
}

struct Shared(Arc<Pretend>);

fn removed(line: String) -> Removed {
    Removed {
        path: PathBuf::from("/copy"),
        line,
        kept: false,
        patch_path: None,
        branch: None,
        new_branch: None,
    }
}

impl Machine for Shared {
    fn first_engine(&self) -> String {
        "first".into()
    }

    fn engines(&self) -> Vec<String> {
        vec!["first".into(), "second".into()]
    }

    fn check_limit(&self) -> Duration {
        LIMIT
    }

    fn engine_for(&self, _: &WorksiteKey, work: Work) -> String {
        let set = lock(&self.0.0).set.clone();
        let mut found = set.into_iter().filter(|(one, _)| *one == work);
        found.next().map_or("first".into(), |(_, name)| name)
    }

    fn model_for(&self, worksite: &WorksiteKey, engine: &str, runs: Runs) -> ModelChoice {
        lock(&self.0.0).settings.model_for(worksite, engine, runs)
    }

    fn engine(&self, name: &str) -> Result<Ready, String> {
        Ok(Ready {
            engine: Arc::new(Scripted(Arc::clone(&self.0), name.to_owned())),
            env: vec![
                ("PATH".into(), "/bin".into()),
                ("KEY".into(), "theirs".into()),
            ],
        })
    }

    fn unpack(&self, _: &dyn Engine) -> Result<PathBuf, String> {
        Ok(PathBuf::from("/files"))
    }

    fn make_copy(&self, _: &WorksiteKey) -> Result<CopyRecord, String> {
        let mut memory = lock(&self.0.0);
        if let Some(why) = memory.no_copy.take() {
            return Err(why);
        }
        // Folders that are there: the crew looks before it starts a program in one.
        let path = std::env::temp_dir().display().to_string();
        memory.copies.push(path.clone());
        Ok(CopyRecord {
            path,
            branch: "job/x".into(),
            base: "refs/heads/main".into(),
            subfolder: None,
        })
    }

    fn remove_copy(&self, _: &WorksiteKey, _: &CopyRecord) -> String {
        lock(&self.0.0).copies.pop();
        "removed".into()
    }

    fn close_copy(
        &self,
        worksite: &WorksiteKey,
        copy: &CopyRecord,
        is_ours: &dyn Fn(&str) -> bool,
    ) -> Result<(Removed, Vec<(String, String)>), String> {
        assert!(is_ours(&copy.branch), "it was noted when it was made");
        let line = self.remove_copy(worksite, copy);
        let landed = lock(&self.0.0).landed;
        let deleted = landed.then(|| (copy.branch.clone(), "refs/kept/x".to_owned()));
        Ok((removed(line), deleted.into_iter().collect()))
    }

    fn has_only_some_folders(&self, _: &WorksiteKey) -> bool {
        false
    }

    fn repository(&self, worksite: &WorksiteKey) -> Result<String, String> {
        Ok(worksite.to_string())
    }

    fn recording(
        &self,
        repository: &str,
        job: Option<&JobId>,
        session: &SessionId,
        count: Option<&str>,
    ) -> Result<Vec<(String, String)>, String> {
        let job = job.map_or("no job", JobId::as_str);
        let words = format!("{repository} {job} {session} {}", count.unwrap_or("0"));
        Ok(vec![("RECORDING".into(), words)])
    }

    fn take_records(&self, keep: &dyn Fn(Vec<Touch>) -> Result<(), String>) -> Result<(), String> {
        let recorded = std::mem::take(&mut lock(&self.0.0).recorded);
        keep(recorded)
    }

    fn renamed(&self, _: &str, _: &str) -> Option<String> {
        lock(&self.0.0).renamed.clone()
    }

    fn missing(&self, _: &str, things: &[(Thing, i64)]) -> Result<Vec<Thing>, String> {
        let missing = lock(&self.0.0).missing.clone();
        let here = things.iter().map(|(thing, _)| thing);
        Ok(here
            .filter(|thing| missing.contains(thing))
            .cloned()
            .collect())
    }

    fn clear(&self, _: &str, thing: &Thing, _: i64) -> Result<Cleared, String> {
        let mut memory = lock(&self.0.0);
        memory.cleared.push(thing.clone());
        let usual = match thing {
            Thing::Worktree(_) => Cleared::Worktree { branch: None },
            Thing::Branch(name) => Cleared::Branch {
                kept: format!("refs/kept/{name}"),
            },
            Thing::Kept(_) => return Err("not this".into()),
        };
        Ok(memory.clearing.pop_front().unwrap_or(usual))
    }

    fn forget_kept(&self, _: &str, kept: &str) -> Result<(), String> {
        lock(&self.0.0).forgotten.push(kept.to_owned());
        Ok(())
    }

    fn floor_folder(&self, worksite: &WorksiteKey, _: &FloorId) -> Result<PathBuf, String> {
        Ok(PathBuf::from(worksite.as_str()))
    }

    fn refresh_floor_folder(
        &self,
        _: &WorksiteKey,
        _: &FloorId,
        may_move: &dyn Fn() -> bool,
    ) -> Result<Option<LeftBehind>, String> {
        let may = may_move();
        let mut memory = lock(&self.0.0);
        memory.refreshed.push(may);
        Ok(memory.left_behind)
    }

    fn remove_floor_folder(&self, _: &WorksiteKey, _: &FloorId) -> Option<Removed> {
        Some(removed("the floor's checkout was removed".into()))
    }

    fn tree(&self, _: &CopyRecord) -> Result<String, String> {
        Ok(lock(&self.0.0).files.clone())
    }

    fn put_back(&self, _: &CopyRecord, tree: &str) -> Result<(), String> {
        let mut memory = lock(&self.0.0);
        if let Some(why) = memory.no_put_back.clone() {
            return Err(why);
        }
        memory.files = tree.into();
        Ok(())
    }

    fn base(&self, _: &CopyRecord) -> Result<String, String> {
        let memory = lock(&self.0.0);
        Ok(if memory.merged {
            memory.files.clone()
        } else {
            "the-base".into()
        })
    }

    fn changed(&self, _: &CopyRecord, from: &str, to: &str) -> Result<Vec<String>, String> {
        Ok(vec![format!("{from}-{to}.rs")])
    }

    fn wake(&self) -> Result<(), String> {
        let mut memory = lock(&self.0.0);
        memory.woken += 1;
        memory.no_wake.clone().map_or(Ok(()), Err)
    }

    fn socket(&self) -> &Path {
        Path::new("/core.sock")
    }

    fn start(&self, start: &Start<'_>) -> Result<(), TerminalError> {
        let mut memory = self.0.reach()?;
        let key = start.env["KEY"].clone();
        memory.recording.push(start.env["RECORDING"].clone());
        memory
            .started
            .push((start.program.to_vec(), start.cwd.to_owned(), key));
        let session = Session {
            id: start.session.clone(),
            state: State::Unknown,
            since_ms: None,
        };
        memory.sessions.insert(session.id.clone(), session);
        Ok(())
    }

    fn end(&self, session: &SessionId) -> Result<(), TerminalError> {
        self.0.reach()?.sessions.remove(session);
        Ok(())
    }

    fn list(&self) -> Result<Vec<Session>, TerminalError> {
        Ok(self.0.reach()?.sessions.values().cloned().collect())
    }

    fn press(&self, _: &SessionId, key: Key) -> Result<(), TerminalError> {
        self.0.reach()?.pressed.push(key);
        Ok(())
    }

    fn screen(&self, session: &SessionId) -> Result<String, TerminalError> {
        match self.0.reach()?.sessions.get(session) {
            Some(_) => Ok("Pick a model\n> _\n\n".into()),
            None => Err(TerminalError::NoSuchSession),
        }
    }

    fn watch(&self) -> Watching {
        let shared = Arc::clone(&self.0);
        Box::new(move |_| {
            let news = lock(&shared.0).news.pop_front();
            if news.is_none() {
                std::thread::sleep(Duration::from_millis(5));
            }
            news
        })
    }
}

struct World {
    folder: PathBuf,
    machine: Arc<Pretend>,
    store: Arc<Store>,
    crew: Arc<Crew>,
    stop: watch::Sender<bool>,
}

impl World {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("crew-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let store = Arc::new(Store::open(&folder.join("db")).expect("a store"));
        let machine = Arc::new(Pretend::default());
        let (stop, _) = watch::channel(false);
        let crew = Self::crew(&store, &machine);
        let world = Self {
            folder,
            machine,
            store,
            crew,
            stop,
        };
        let worksite = AddWorksite {
            key: world.worksite(),
            label: None,
        };
        let added = world.store.add_worksite(&Caller::Human, &worksite, 1);
        added.expect("a worksite");
        world
    }

    fn crew(store: &Arc<Store>, machine: &Arc<Pretend>) -> Arc<Crew> {
        let machine = Arc::new(Shared(Arc::clone(machine)));
        Crew::new(Arc::clone(store), machine, "http://here".into()).expect("a crew")
    }

    /// The server comes back over the same store and the same machine.
    fn restart_server(&mut self) {
        self.crew = Self::crew(&self.store, &self.machine);
    }

    fn follow(&self) {
        let (crew, stopped) = (Arc::clone(&self.crew), self.stop.subscribe());
        std::thread::spawn(move || crew.follow(&stopped));
    }

    fn worksite(&self) -> WorksiteKey {
        WorksiteKey::parse(&self.folder.display().to_string()).expect("a worksite")
    }

    fn floor(&self) -> AgentId {
        let agent = self.crew.open_floor(&Caller::Human, &self.worksite());
        id(&agent.expect("a floor"))
    }

    fn job(&self, name: &str) -> AgentId {
        let wanted = OpenJob {
            worksite: self.worksite(),
            name: name.into(),
            level: None,
        };
        id(&self.crew.open_job(&Caller::Human, &wanted).expect("a job"))
    }

    fn memory(&self) -> MutexGuard<'_, Memory> {
        lock(&self.machine.0)
    }

    fn news(&self, news: News) {
        self.memory().news.push_back(news);
    }

    /// Everything the machine has, as a new connection tells it.
    fn all(&self) {
        let all = self.memory().sessions.values().cloned().collect();
        self.news(News::All(all));
    }

    /// The session of an agent, once it has one.
    fn session(&self, agent: &AgentId) -> SessionId {
        until("a session", || {
            let record = self.store.agent(agent).expect("an agent");
            let session = session_of(&record).cloned();
            session.filter(|s| self.memory().sessions.contains_key(s))
        })
    }

    /// Its adapter calls from the conversation `talk`.
    fn opened(&self, agent: &AgentId, talk: &str) -> SessionId {
        let session = self.session(agent);
        self.store
            .open_session(&session, talk, now())
            .expect("open");
        session
    }

    fn becomes(&self, session: &SessionId, state: State) {
        let session = Session {
            id: session.clone(),
            state,
            since_ms: Some(7),
        };
        let mut memory = self.memory();
        memory.sessions.insert(session.id.clone(), session.clone());
        memory.news.push_back(News::One(session));
    }

    fn state(&self, agent: &AgentId) -> AgentState {
        self.crew.agent(agent).expect("an agent").state
    }

    fn reaches(&self, agent: &AgentId, wanted: &AgentState) {
        until(&format!("{wanted:?}"), || {
            (self.state(agent) == *wanted).then_some(())
        });
    }

    fn ended(&self, agent: &AgentId) -> String {
        until("the end", || match self.state(agent) {
            AgentState::Ended { why } => Some(why),
            _ => None,
        })
    }
}

impl Drop for World {
    fn drop(&mut self) {
        self.stop.send_replace(true);
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn id(agent: &Agent) -> AgentId {
    match &agent.person {
        Person::Foreman { agent_id, .. } | Person::Operator { agent_id, .. } => agent_id.clone(),
        other => panic!("not an agent: {other:?}"),
    }
}

fn until<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(Instant::now() < end, "{what} never came");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn an_agent_starts_in_its_folder_with_a_key_and_shows_what_it_does() {
    let world = World::new();
    world.follow();
    world.all();
    let floor = world.floor();
    assert_eq!(world.state(&floor), AgentState::Starting);
    world.session(&floor);
    let job = world.job("kestrel");
    let session = world.opened(&job, "talk");
    world.becomes(&session, State::Working);
    world.reaches(&job, &AgentState::Working);
    let seen = world.crew.agent(&job).expect("an agent");
    assert_eq!(seen.since, Some(7));
    assert_eq!(seen.copy.map(|copy| copy.branch), Some("job/x".into()));
    {
        let memory = world.memory();
        assert_eq!(memory.started[0].1, Path::new(world.worksite().as_str()));
        let (program, folder, key) = &memory.started[1];
        assert_eq!(*program, ["engine", "new"]);
        assert_eq!(*folder, std::env::temp_dir());
        let credential = world.store.identify(key, now()).expect("look up");
        let who = credential.expect("the key counts").caller;
        assert!(matches!(who, Caller::Operator { agent, .. } if agent == job));
    }
    // The last state that was seen is not shown as if it were still so.
    world.news(News::Lost);
    world.reaches(&job, &AgentState::Unknown);
    world.all();
    world.reaches(&job, &AgentState::Working);
}

#[test]
fn a_server_does_not_start_when_it_cannot_read_what_the_last_one_left() {
    let world = World::new();
    let path = world.folder.join("broken");
    drop(Store::open(&path).expect("a store"));
    let store = Arc::new(Store::open(&path).expect("the store again"));
    // Only the first page of the file is left, so that it opens and nothing in it can be read.
    let file = std::fs::OpenOptions::new().write(true).open(&path);
    file.and_then(|file| file.set_len(4096)).expect("cut short");
    let machine = Arc::new(Shared(Arc::clone(&world.machine)));
    let crew = Crew::new(store, machine, "http://here".into());
    assert!(matches!(crew, Err(StoreError::Broken(_))));
}

#[test]
fn terminals_that_cannot_come_back_are_shown_until_they_do() {
    let world = World::new();
    world.follow();
    world.news(News::Lost);
    let waits = || world.crew.waiting().expect("a list").agents.len();
    // Nobody needs the terminals yet, so they are left alone.
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(world.memory().woken, 0);

    world.memory().no_wake = Some("no core\nhere".into());
    let floor = world.floor();
    assert_eq!(world.ended(&floor), "no core\u{fffd}here");
    world.memory().no_wake = None;
    world.crew.restart(&Caller::Human, &floor).expect("restart");
    let session = world.opened(&floor, "talk");
    world.becomes(&session, State::Working);
    world.all();
    world.reaches(&floor, &AgentState::Working);
    assert_eq!(waits(), 0);

    // What holds the terminals stops, and calls them lost before it is gone.
    world.memory().no_wake = Some("no core".into());
    world.becomes(&session, State::Gone(End::Lost));
    std::thread::sleep(Duration::from_millis(50));
    world.memory().unreachable = true;
    world.news(News::Lost);
    let line = "no core".to_owned();
    world.reaches(&floor, &AgentState::Failed { line });
    assert_eq!(waits(), 1);
    std::thread::sleep(STOPPING * 2);
    assert_eq!(waits(), 1);
    assert!(matches!(world.state(&floor), AgentState::Failed { .. }));
    // The terminals are back, without what ran in them. The agent goes on in a new session.
    {
        let mut memory = world.memory();
        (memory.no_wake, memory.unreachable) = (None, false);
        memory.sessions.clear();
    }
    world.all();
    assert_ne!(world.session(&floor), session);
    world.all();
    world.reaches(&floor, &AgentState::Starting);
    assert_eq!(waits(), 0);
}

#[test]
fn what_goes_wrong_is_said_by_the_agent_and_a_restart_goes_on() {
    let world = World::new();
    world.follow();
    world.all();
    world.floor();
    world.memory().no_copy = Some("git said no\u{1b}[2J".into());
    let job = world.job("kestrel");
    let why = world.ended(&job);
    assert_eq!(why, "git said no\u{fffd}[2J");

    world.crew.restart(&Caller::Human, &job).expect("restart");
    let session = world.opened(&job, "talk");
    world.becomes(&session, State::Gone(End::Exited(3)));
    assert!(
        world
            .ended(&job)
            .ends_with("exit code 3. The last line it showed: > _")
    );
    // Its terminal stays, to be read.
    assert!(world.crew.screen(&job).expect("a screen").contains("Pick"));

    world.crew.restart(&Caller::Human, &job).expect("restart");
    let next = world.opened(&job, "lost");
    assert_ne!(next, session);
    world.crew.restart(&Caller::Human, &job).expect("restart");
    let last = world.session(&job);
    let memory = world.memory();
    let resumed: Vec<&str> = memory.started[1..]
        .iter()
        .map(|s| s.0[1].as_str())
        .collect();
    assert_eq!(resumed, ["new", "talk", "new"]);
    assert_eq!(memory.copies.len(), 1, "one copy for all its runs");
    let left: Vec<_> = memory.sessions.keys().collect();
    assert!(left.contains(&&last) && !left.contains(&&session) && !left.contains(&&next));
}

#[test]
fn a_new_server_takes_back_what_runs_and_goes_on_with_what_was_lost() {
    let mut world = World::new();
    world.floor();
    let [kept, lost, crashed] = ["a", "b", "c"].map(|name| {
        let job = world.job(name);
        let session = world.opened(&job, name);
        (job, session)
    });
    world.memory().sessions.remove(&lost.1);
    world.becomes(&crashed.1, State::Gone(End::Exited(1)));
    world.becomes(&kept.1, State::Idle);
    world.memory().news.clear();
    // One that was still being prepared, and a program whose session the store has ended.
    let ids = (&JobId::mint(1), &AgentId::mint(1));
    let half = world.store.open_job(
        &Caller::Human,
        &world.worksite(),
        ("d", JobLevel::Default),
        ids,
        1,
    );
    let half = half.expect("a job").id;
    let stranger = SessionId::mint(5);
    world.becomes(&stranger, State::Idle);
    world.memory().news.clear();

    world.restart_server();
    let started = world.memory().started.len();
    world.follow();
    world.all();
    world.reaches(&kept.0, &AgentState::Idle);
    assert!(world.ended(&crashed.0).contains("exit code 1"));
    assert!(world.ended(&half).contains("Restart it"));
    until("a new run", || {
        (world.memory().started.len() > started).then_some(())
    });
    let again = world.session(&lost.0);
    assert_ne!(again, lost.1);
    assert_eq!(
        session_of(&world.store.agent(&kept.0).expect("one")),
        Some(&kept.1)
    );
    until("the stranger's end", || {
        (!world.memory().sessions.contains_key(&stranger)).then_some(())
    });
    let memory = world.memory();
    assert_eq!(memory.started.len(), started + 1);
    assert_eq!(memory.started[started].0[1], "b", "the same conversation");
}

#[test]
fn closing_takes_everything_down_and_nothing_when_the_machine_does_not_answer() {
    let world = World::new();
    world.follow();
    world.all();
    let floor = world.floor();
    let job = world.job("kestrel");
    let session = world.opened(&job, "talk");
    let ticket = FileTicket {
        worksite: world.worksite(),
        title: "Work".into(),
        body: "Do it.".into(),
        parent: None,
        waits_for: vec![],
        labels: vec![],
        key: None,
    };
    let filed = world.store.file_ticket(&Caller::Human, &ticket, 0, 1);
    let number = filed.expect("a ticket").number;
    let close = ActOnTicket {
        action: TicketAction::Close {
            reason: CloseReason::Dropped,
        },
        text: "no".into(),
        branch: None,
        pull: None,
    };
    let done = world
        .store
        .act_on_ticket(&Caller::Human, &world.worksite(), number, &close, 2);
    done.expect("close");

    assert!(
        world.crew.close(&Caller::Human, &floor).is_err(),
        "a job is open"
    );
    let floors = world.session(&floor);
    assert!(world.memory().sessions.contains_key(&floors));
    world.memory().unreachable = true;
    assert!(world.crew.close(&Caller::Human, &job).is_err());
    assert_eq!(world.memory().copies.len(), 1);
    world.memory().unreachable = false;

    let closed = world.crew.close(&Caller::Human, &job).expect("close");
    let note = AgentState::Closed {
        note: Some("removed".into()),
    };
    assert_eq!(closed.state, note);
    assert!(!world.memory().sessions.contains_key(&session));
    assert_eq!(world.memory().copies.len(), 0);
    // Late news of it, and closing it again, change nothing.
    world.news(News::One(Session {
        id: session,
        state: State::Gone(End::Killed),
        since_ms: None,
    }));
    assert_eq!(
        world.crew.close(&Caller::Human, &job).expect("again").state,
        note
    );
    assert!(world.crew.restart(&Caller::Human, &job).is_err());
    world.crew.close(&Caller::Human, &floor).expect("the floor");
}

#[test]
fn an_engine_that_never_calls_is_starting_for_as_long_as_its_program_runs() {
    let world = World::new();
    let floor = world.floor();
    let session = world.session(&floor);
    world.follow();
    let question = State::Blocked {
        on: Wait::Question,
        line: "Import?".into(),
    };
    world.all();
    world.becomes(&session, question);
    world.reaches(
        &floor,
        &AgentState::Blocked {
            on: WaitsFor::Question,
            line: "Import?".into(),
        },
    );
    world.becomes(&session, State::Idle);
    world.reaches(&floor, &AgentState::Starting);
    let much_later = now() + 86_400_000;
    world.crew.tell_of_stopped(much_later).expect("look");
    let shown = world.crew.agent(&floor).expect("an agent");
    assert_eq!(shown.state, AgentState::Starting);
    assert!(shown.since.is_some(), "it says since when");
    assert_eq!(world.session(&floor), session);

    // Only the end of its program ends it.
    world.becomes(&session, State::Gone(End::Exited(1)));
    assert!(world.ended(&floor).contains("exit code 1"));
}

#[test]
fn jobs_are_told_in_the_words_of_the_terminals_and_not_when_nobody_can_see_them() {
    let world = World::new();
    world.follow();
    world.all();
    world.floor();
    let status = |job: &AgentId| {
        let jobs = world.crew.jobs(&world.worksite()).expect("jobs");
        assert_eq!(jobs.len(), 2, "a job is there until it is closed");
        let found = jobs.into_iter().find(|(agent, _)| id(agent) == *job);
        found.expect("the job").1
    };
    let reaches = |job: &AgentId, wanted: Status| {
        until(wanted.as_str(), || (status(job) == wanted).then_some(()));
    };
    let other = world.job("heron");
    world.opened(&other, "other");
    let job = world.job("kestrel");
    assert_eq!(status(&job), Status::Starting);
    let session = world.opened(&job, "talk");
    let line = String::new;
    let blocked = State::Blocked {
        on: Wait::Permission,
        line: line(),
    };
    for (state, wanted) in [
        (State::Working, Status::Working),
        (State::Done, Status::Idle),
        (blocked, Status::Blocked),
        (State::Error { line: line() }, Status::Error),
        (State::Idle, Status::Idle),
    ] {
        world.becomes(&session, state);
        reaches(&job, wanted);
    }
    world.memory().no_wake = Some("no core".into());
    world.news(News::Lost);
    reaches(&job, Status::Unseen);
    world.memory().no_wake = None;
    world.all();
    reaches(&job, Status::Idle);
    world.becomes(&session, State::Gone(End::Exited(0)));
    reaches(&job, Status::Ended);
}

#[test]
fn an_agent_that_stopped_with_open_work_waits_for_the_person() {
    let world = World::new();
    world.follow();
    world.all();
    world.floor();
    let job = world.job("kestrel");
    let session = world.opened(&job, "talk");
    let operator = world.store.caller_for_agent(&job).expect("a caller");
    let ticket = FileTicket {
        worksite: world.worksite(),
        title: "Work".into(),
        body: "Do it.".into(),
        parent: None,
        waits_for: vec![],
        labels: vec![],
        key: None,
    };
    let filed = world.store.file_ticket(&Caller::Human, &ticket, 0, 1);
    let ticket = filed.expect("a ticket");
    let act = |who: &Caller, action| {
        let act = ActOnTicket {
            action,
            text: "x".into(),
            branch: None,
            pull: None,
        };
        let done = world
            .store
            .act_on_ticket(who, &world.worksite(), ticket.number, &act, 2);
        done.expect("act");
    };
    let waiting = || {
        let found = world.crew.waiting().expect("read");
        found.agents.iter().map(id).collect::<Vec<_>>()
    };
    world.becomes(&session, State::Done);
    world.reaches(&job, &AgentState::Done);
    assert_eq!(waiting(), [], "it holds nothing");
    act(&Caller::Human, TicketAction::Promote { rank: None });
    act(&operator, TicketAction::Claim);
    assert_eq!(waiting(), std::slice::from_ref(&job));
    world.becomes(&session, State::Working);
    world.reaches(&job, &AgentState::Working);
    assert_eq!(waiting(), []);
    let failed = State::Error {
        line: "limit".into(),
    };
    world.becomes(&session, failed);
    until("the failure", || (waiting() == [job.clone()]).then_some(()));
}

#[test]
fn a_transcript_goes_on_where_it_was_until_the_conversation_is_another() {
    let world = World::new();
    let floor = world.floor();
    let read = |from: Option<&str>| world.crew.transcript(&floor, from).expect("read");
    assert!(read(None).entries.is_empty());
    // An engine may write nothing down before the first turn.
    let session = world.opened(&floor, "unwritten");
    let nothing = read(None);
    assert_eq!((nothing.entries.len(), nothing.fresh), (0, true));
    world.store.open_session(&session, "talk", 8).expect("move");
    let first = read(Some(&nothing.next));
    assert_eq!((first.entries.len(), first.fresh), (2, true));
    let next = read(Some(&first.next));
    assert_eq!((next.entries.len(), next.fresh), (0, false));
    for bad in ["", "x", "x.1", "-.-"] {
        assert!(read(Some(bad)).fresh);
    }
    world
        .store
        .open_session(&session, "other", 9)
        .expect("move");
    let other = read(Some(&next.next));
    assert_eq!((other.entries.len(), other.fresh), (2, true));

    world.crew.press(&floor, Key::Escape).expect("stop");
    assert_eq!(world.memory().pressed, [Key::Escape]);
}

#[test]
fn a_foreman_hears_once_of_an_operator_that_does_not_go_on() {
    let world = World::new();
    world.follow();
    world.all();
    let floor = world.floor();
    let job = world.job("kestrel");
    let session = world.opened(&job, "talk");
    let operator = world.store.caller_for_agent(&job).expect("a caller");
    let line = world.store.agent(&floor).expect("it").conversation_id;
    let heard = || -> Vec<String> {
        let page = world.store.posts(&Caller::Human, line, None, None);
        page.expect("posts")
            .posts
            .into_iter()
            .map(|p| p.text)
            .collect()
    };
    // No state here has a time, so each counts as old.
    let look = || world.crew.tell_of_stopped(now()).expect("look");
    let rests = |state: State, seen: &AgentState| {
        world.becomes(&session, state);
        world.reaches(&job, seen);
        look();
        look();
    };
    rests(State::Done, &AgentState::Done);
    assert!(heard().is_empty(), "it has nothing to do");

    let ticket = FileTicket {
        worksite: world.worksite(),
        title: "Work".into(),
        body: "Do it.".into(),
        parent: None,
        waits_for: vec![],
        labels: vec![],
        key: None,
    };
    let filed = world.store.file_ticket(&Caller::Human, &ticket, 0, 1);
    let number = filed.expect("a ticket").number;
    let act = |who: &Caller, action| {
        let act = ActOnTicket {
            action,
            text: "x".into(),
            branch: None,
            pull: None,
        };
        let done = world
            .store
            .act_on_ticket(who, &world.worksite(), number, &act, 2);
        done.expect("act");
    };
    act(&Caller::Human, TicketAction::Promote { rank: None });
    act(&operator, TicketAction::Claim);
    look();
    look();
    assert_eq!(heard().len(), 1);
    assert!(heard()[0].contains("kestrel has ended its turn"));

    // After another turn it is news again, unless the ticket was blocked with a reason.
    rests(State::Working, &AgentState::Working);
    rests(State::Done, &AgentState::Done);
    assert_eq!(heard().len(), 2);
    rests(State::Working, &AgentState::Working);
    act(&operator, TicketAction::Block);
    rests(State::Done, &AgentState::Done);
    assert_eq!(heard().len(), 2);

    let failed = State::Error {
        line: "limit".into(),
    };
    let seen = AgentState::Failed {
        line: "limit".into(),
    };
    rests(failed, &seen);
    assert!(heard()[2].contains(r#"failed: "limit"."#));
    let blocked = State::Blocked {
        on: Wait::Permission,
        line: "Allow?".into(),
    };
    let seen = AgentState::Blocked {
        on: WaitsFor::Permission,
        line: "Allow?".into(),
    };
    rests(blocked, &seen);
    assert!(heard()[3].contains(r#"waits for an answer: "Allow?"."#));
    world.becomes(&session, State::Gone(End::Killed));
    world.ended(&job);
    look();
    let all = heard();
    assert_eq!(all.len(), 5);
    assert!(
        all[4].contains("start it again with restart_job"),
        "{all:?}"
    );
}

#[test]
fn a_job_with_open_work_is_closed_at_the_second_call() {
    let world = World::new();
    world.floor();
    let job = world.job("kestrel");
    world.session(&job);
    let check = || world.crew.check_wrapped_up(&job);
    let said = |result: Result<(), ApiError>| result.unwrap_err().into_words().expect("words");
    // On this machine every working copy has a file that is not committed.
    let first = said(check());
    assert!(
        first.contains("1 of its files are not committed"),
        "{first}"
    );
    assert!(first.contains("Call close_job again"), "{first}");
    assert!(check().is_ok());

    // What came since then is said once too.
    let ticket = FileTicket {
        worksite: world.worksite(),
        title: "Work".into(),
        body: "Do it.".into(),
        parent: None,
        waits_for: vec![],
        labels: vec![],
        key: None,
    };
    let filed = world.store.file_ticket(&Caller::Human, &ticket, 0, 1);
    let number = filed.expect("a ticket").number;
    let operator = world.store.caller_for_agent(&job).expect("a caller");
    for (who, action) in [
        (&Caller::Human, TicketAction::Promote { rank: None }),
        (&operator, TicketAction::Claim),
    ] {
        let act = ActOnTicket {
            action,
            text: "x".into(),
            branch: None,
            pull: None,
        };
        let done = world
            .store
            .act_on_ticket(who, &world.worksite(), number, &act, 2);
        done.expect("act");
    }
    assert!(said(check()).contains("it holds ticket #1"));
    assert!(check().is_ok());
}

#[test]
fn a_foremans_checkout_is_brought_up_to_date_between_its_turns() {
    let world = World::new();
    world.follow();
    let floor = world.floor();
    let session = world.opened(&floor, "talk");
    world.all();
    let line = world.store.agent(&floor).expect("it").conversation_id;
    let told = || {
        let page = world.store.posts(&Caller::Human, line, None, None);
        page.expect("posts").posts.len()
    };
    let is = |state: State, seen: &AgentState| {
        world.becomes(&session, state);
        world.reaches(&floor, seen);
    };
    let look = |at: i64| world.crew.refresh_floors(at).expect("look");
    let looked = |times: usize| {
        until("a look", || {
            (world.memory().refreshed.len() == times).then_some(())
        });
    };

    // The server looks by itself as well, by the real time.
    let start = now();
    is(State::Working, &AgentState::Working);
    look(start);
    assert!(world.memory().refreshed.is_empty(), "not in a turn");

    is(State::Done, &AgentState::Done);
    look(start);
    looked(1);
    look(start + 1);
    assert_eq!(told(), 0);

    world.memory().left_behind = Some(LeftBehind {
        by: 2,
        because: Unsaved::Commits,
    });
    look(start + LOOK_EVERY_MS);
    looked(2);
    until("a word", || (told() == 1).then_some(()));
    look(start + 2 * LOOK_EVERY_MS);
    looked(3);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(told(), 1, "it is told once");
    assert_eq!(world.memory().refreshed, [true; 3]);
}

#[test]
fn what_a_foreman_leaves_lying_comes_back_to_it_when_it_is_at_rest() {
    let world = World::new();
    world.follow();
    world.all();
    let floor = world.floor();
    let boss = world.opened(&floor, "boss");
    let job = world.job("kestrel");
    let session = world.opened(&job, "talk");
    let operator = world.store.caller_for_agent(&job).expect("a caller");
    let over = world.store.caller_for_agent(&floor).expect("a caller");
    let line = world.store.agent(&floor).expect("it").conversation_id;
    let reminders = || -> Vec<String> {
        let page = world.store.posts(&Caller::Human, line, None, None);
        let said = page.expect("posts").posts.into_iter().map(|p| p.text);
        said.filter(|text| text.starts_with("This still waits"))
            .collect()
    };
    let start = now();
    let look = |minutes: i64| {
        let at = start + minutes * 60_000 + 30_000;
        world.crew.remind_foremen(at).expect("look");
        reminders().len()
    };
    let ticket = FileTicket {
        worksite: world.worksite(),
        title: "Work".into(),
        body: "Do it.".into(),
        parent: None,
        waits_for: vec![],
        labels: vec![],
        key: None,
    };
    let filed = world.store.file_ticket(&Caller::Human, &ticket, 0, 1);
    let ticket = filed.expect("a ticket");
    for (who, action) in [
        (&Caller::Human, TicketAction::Promote { rank: None }),
        (&operator, TicketAction::Claim),
    ] {
        let act = ActOnTicket {
            action,
            text: "x".into(),
            branch: None,
            pull: None,
        };
        let done = world
            .store
            .act_on_ticket(who, &world.worksite(), ticket.number, &act, 2);
        done.expect("act");
    }
    world.becomes(&boss, State::Working);
    world.reaches(&floor, &AgentState::Working);
    world.becomes(&session, State::Working);
    world.reaches(&job, &AgentState::Working);
    assert_eq!((look(0), look(60)), (0, 0), "nothing waits for it");

    // An operator asks to change its plan, which holds it, and asks something in its ticket.
    let step = NewStep {
        kind: StepKind::Build,
        goal: "add".into(),
        criteria: vec!["it adds".into()],
    };
    let plan = (&["sums".to_owned()][..], &[ticket.number][..], &[step][..]);
    world
        .store
        .file_plan(&operator, plan, ("tree", "base"), 3)
        .expect("a plan");
    let change = Change {
        reason: "wrong".into(),
        goals: Some(vec!["products".into()]),
        ..Change::default()
    };
    let plan = world.store.change_plan(&operator, &change, 4);
    let plan = plan.expect("a held plan");
    let say = |text: &str| WritePost {
        text: text.into(),
        key: None,
        mentions: vec![],
        attachments: vec![],
    };
    let found = world
        .store
        .ticket(&Caller::Human, &world.worksite(), ticket.number);
    let there = found.expect("it").ticket.conversation_id;
    world
        .store
        .write_post(&operator, there, &say("Which?"), 5)
        .expect("a question");
    assert_eq!((look(61), look(75)), (0, 0), "it works on something");
    world.becomes(&boss, State::Idle);
    world.reaches(&floor, &AgentState::Idle);
    assert_eq!((look(76), look(77)), (1, 1));
    let said = reminders().remove(0);
    assert!(said.contains("plan of kestrel is held"), "{said}");

    // What it dealt with is gone from the list. The question still waits, and shows by the turn that has ended.
    let Stage::Held { hold, .. } = plan.plan.stage else {
        panic!("not held");
    };
    let agrees = ActOnPlan::Approve {
        hold,
        text: "yes".into(),
    };
    world
        .store
        .act_on_plan(&over, plan.id, &agrees, "tree", 7)
        .expect("approve");
    world.becomes(&session, State::Done);
    world.reaches(&job, &AgentState::Done);
    assert_eq!((look(100), look(109), look(110)), (1, 1, 2));
    let said = reminders().remove(1);
    assert!(
        said.contains("kestrel has ended its turn") && said.contains("answer there what it asked")
    );
    assert!(!said.contains("held"), "{said}");
    let answer = world.store.write_post(&over, there, &say("This."), 6);
    answer.expect("answer");
    world.becomes(&session, State::Working);
    world.reaches(&job, &AgentState::Working);
    assert_eq!((look(111), look(190)), (2, 2), "it goes on");

    world.becomes(&session, State::Gone(End::Killed));
    world.ended(&job);
    assert_eq!((look(200), look(209), look(210)), (2, 2, 3));
    let said = reminders().remove(2);
    assert!(said.contains("operator of kestrel does not run"), "{said}");
    world.crew.restart(&over, &job).expect("restart");
    assert_eq!((look(211), look(400)), (3, 3), "it runs again");
}
