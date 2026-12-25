//! What the crew needs from the machine: working copies, terminals, the person's environment and an engine. A trait, so
//! that the crew's own rules can be tested without any of them.

use crate::{Folders, Settings};
use boathouse_domain::fleet::LeftBehind;
use boathouse_domain::{DockId, PlaceKey, SessionId};
use boathouse_engine::Engine;
use boathouse_host::git::{self, Context, Setup, WorkingCopy};
use boathouse_host::run::SystemRunner;
use boathouse_host::terminals::{Key, News, Session, Start, TerminalError, Terminals, core_socket};
use boathouse_host::{SystemRandom, shell, unpack};
use boathouse_store::CopyRecord;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

/// Makes the engine, given the environment that the person's login shell sets up.
pub type MakeEngine = Box<dyn Fn(&[(String, String)]) -> Arc<dyn Engine> + Send + Sync>;

/// The engine, and the environment its sessions run in.
#[derive(Clone)]
pub(crate) struct Ready {
    pub engine: Arc<dyn Engine>,
    pub env: Vec<(String, String)>,
}

/// Waits for the next news of the sessions, for as long as it is told.
pub(crate) type Watching = Box<dyn FnMut(Duration) -> Option<News> + Send>;

/// Errors are words for the person.
pub(crate) trait Machine: Send + Sync {
    fn ready(&self) -> Result<Ready, String>;
    /// Unpacks the engine's files and answers with their folder.
    fn unpack(&self, engine: &dyn Engine) -> Result<PathBuf, String>;
    fn make_copy(&self, place: &PlaceKey) -> Result<CopyRecord, String>;
    /// Says what became of it.
    fn remove_copy(&self, place: &PlaceKey, copy: &CopyRecord) -> String;
    /// The folder a dockmaster works in, made when it is not there: a checkout of its own, or the place outside git.
    fn dock_folder(&self, place: &PlaceKey, dock: &DockId) -> Result<PathBuf, String>;
    /// Brings that checkout up to date, unless it would lose something. `may_move` is asked right before.
    fn refresh_dock_folder(
        &self,
        place: &PlaceKey,
        dock: &DockId,
        may_move: &dyn Fn() -> bool,
    ) -> Result<Option<LeftBehind>, String>;
    /// Says what became of that checkout, when there was one.
    fn remove_dock_folder(&self, place: &PlaceKey, dock: &DockId) -> Option<String>;
    /// The files of a working copy as they are now, as a git tree.
    fn tree(&self, copy: &CopyRecord) -> Result<String, String>;
    /// Makes the files of a working copy what they were when that tree was taken.
    fn put_back(&self, copy: &CopyRecord, tree: &str) -> Result<(), String>;
    /// The commit that a working copy's branch started from.
    fn base(&self, copy: &CopyRecord) -> Result<String, String>;
    /// The files that differ between two trees.
    fn changed(&self, copy: &CopyRecord, from: &str, to: &str) -> Result<Vec<String>, String>;
    /// Makes sure that something runs which can hold terminals. Never stops or restarts it.
    fn wake(&self) -> Result<(), String>;
    /// Where that listens.
    fn socket(&self) -> &Path;
    fn start(&self, start: &Start<'_>) -> Result<(), TerminalError>;
    fn end(&self, session: &SessionId) -> Result<(), TerminalError>;
    fn list(&self) -> Result<Vec<Session>, TerminalError>;
    fn press(&self, session: &SessionId, key: Key) -> Result<(), TerminalError>;
    fn screen(&self, session: &SessionId) -> Result<String, TerminalError>;
    fn watch(&self) -> Watching;
}

pub(crate) struct RealMachine {
    terminals: Terminals,
    make_engine: MakeEngine,
    ready: Mutex<Option<Ready>>,
    engines: PathBuf,
    copies: PathBuf,
    setup: BTreeMap<PlaceKey, String>,
}

impl RealMachine {
    pub fn new(
        folders: &Folders,
        settings: &Settings,
        make_engine: MakeEngine,
    ) -> Result<Self, String> {
        let program = std::env::current_exe().map_err(|e| format!("find this program: {e}"))?;
        let socket = core_socket(|name| std::env::var_os(name)).ok_or("set HOME")?;
        let owner = folders.state().display().to_string();
        let launcher = vec![program.display().to_string(), crate::HOLD.to_owned()];
        Ok(Self {
            terminals: Terminals::new(socket, &owner, launcher),
            make_engine,
            ready: Mutex::new(None),
            engines: folders.state().join("engines"),
            copies: folders.state().join("copies"),
            setup: settings.setup.clone(),
        })
    }

    fn with_git<T>(&self, work: impl FnOnce(&Context<'_>) -> T) -> T {
        work(&Context {
            runner: &SystemRunner,
            random: &SystemRandom,
            now: SystemTime::now(),
            copies: self.copies.clone(),
            ssh_command: std::env::var("GIT_SSH_COMMAND").ok(),
        })
    }
}

impl Machine for RealMachine {
    /// Asks the shell once. An answer that did not come is asked for again the next time.
    fn ready(&self) -> Result<Ready, String> {
        let mut known = self.ready.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(ready) = known.as_ref() {
            return Ok(ready.clone());
        }
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_owned());
        let env = shell::environment(&SystemRunner, &shell)?;
        let engine = (self.make_engine)(&env);
        engine.installed().map_err(|e| e.to_string())?;
        Ok(known.insert(Ready { engine, env }).clone())
    }

    fn unpack(&self, engine: &dyn Engine) -> Result<PathBuf, String> {
        let files = engine.files();
        let files: Vec<(&str, &[u8])> = files.iter().map(|f| (f.path, f.contents)).collect();
        unpack::unpack(&self.engines, &files).map_err(|e| format!("unpack the engine's files: {e}"))
    }

    fn make_copy(&self, place: &PlaceKey) -> Result<CopyRecord, String> {
        let ready = self.ready()?;
        let folder = Path::new(place.as_str());
        let setup = self.setup.get(place).map(|command| Setup {
            command,
            env: &ready.env,
        });
        self.with_git(|ctx| {
            let repository = git::find_repository(ctx, folder)?;
            git::make_copy(ctx, &repository, folder, setup)
        })
        .map(|copy| CopyRecord {
            path: copy.path.display().to_string(),
            branch: copy.branch,
            base: copy.base,
            subfolder: copy.subfolder,
        })
        .map_err(|e| e.message)
    }

    fn remove_copy(&self, place: &PlaceKey, copy: &CopyRecord) -> String {
        let record = WorkingCopy {
            path: PathBuf::from(&copy.path),
            branch: copy.branch.clone(),
            base: copy.base.clone(),
            subfolder: copy.subfolder.clone(),
        };
        self.with_git(
            |ctx| match git::find_repository(ctx, Path::new(place.as_str())) {
                Ok(repository) => git::remove_copy(ctx, &repository, &record).line,
                Err(e) => format!("Its working copy stays at {}: {}", copy.path, e.message),
            },
        )
    }

    fn dock_folder(&self, place: &PlaceKey, dock: &DockId) -> Result<PathBuf, String> {
        self.with_git(|ctx| git::dock_folder(ctx, Path::new(place.as_str()), dock))
            .map_err(|e| e.message)
    }

    fn refresh_dock_folder(
        &self,
        place: &PlaceKey,
        dock: &DockId,
        may_move: &dyn Fn() -> bool,
    ) -> Result<Option<LeftBehind>, String> {
        self.with_git(|ctx| {
            git::refresh_dock_folder(ctx, Path::new(place.as_str()), dock, may_move)
        })
        .map_err(|e| e.message)
    }

    fn remove_dock_folder(&self, place: &PlaceKey, dock: &DockId) -> Option<String> {
        self.with_git(|ctx| git::remove_dock_folder(ctx, Path::new(place.as_str()), dock))
            .map(|removed| removed.line)
    }

    fn tree(&self, copy: &CopyRecord) -> Result<String, String> {
        git::patch::capture_tree(Path::new(&copy.path), &SystemRunner).map_err(|e| e.message)
    }

    fn put_back(&self, copy: &CopyRecord, tree: &str) -> Result<(), String> {
        git::patch::put_back(Path::new(&copy.path), tree, &SystemRunner).map_err(|e| e.message)
    }

    fn base(&self, copy: &CopyRecord) -> Result<String, String> {
        git::patch::base_commit(Path::new(&copy.path), &copy.base, &SystemRunner)
            .map_err(|e| e.message)
    }

    fn changed(&self, copy: &CopyRecord, from: &str, to: &str) -> Result<Vec<String>, String> {
        git::patch::changed_paths(Path::new(&copy.path), from, to, &SystemRunner)
            .map_err(|e| e.message)
    }

    fn wake(&self) -> Result<(), String> {
        self.terminals.wake(&SystemRunner, || Ok(self.ready()?.env))
    }

    fn socket(&self) -> &Path {
        self.terminals.socket()
    }

    fn start(&self, start: &Start<'_>) -> Result<(), TerminalError> {
        self.terminals.start(start)
    }

    fn end(&self, session: &SessionId) -> Result<(), TerminalError> {
        self.terminals.end(session)
    }

    fn list(&self) -> Result<Vec<Session>, TerminalError> {
        self.terminals.list()
    }

    fn press(&self, session: &SessionId, key: Key) -> Result<(), TerminalError> {
        self.terminals.press(session, key)
    }

    fn screen(&self, session: &SessionId) -> Result<String, TerminalError> {
        self.terminals.screen(session)
    }

    fn watch(&self) -> Watching {
        let watch = self.terminals.watch();
        Box::new(move |limit| watch.next(limit))
    }
}
