//! The built server on a machine of its own: a private `herdr-core` that nobody is attached to, a home and a
//! repository, all in folders of their own. The core that a person runs is never touched.
//!
//! An engine's crate writes a function that sets it up and names it in [`server_tests!`], which has every test that all
//! engines share.

mod by_hand;
mod comes_back;
mod guards;
mod keeper;
#[cfg(test)]
mod killed;
mod own_folders;
mod phase_2;
mod phase_3;
mod server;
mod two_engines;
mod upgrade;

pub use by_hand::{by_hand, in_a_workspace};
pub use comes_back::comes_back;
pub use guards::guards;
pub use own_folders::own_folders;
pub use phase_2::phase_2;
pub use phase_3::{AfterStop, phase_3};
pub use server::{Agent, Answer, Server};
pub use two_engines::two_engines;
pub use upgrade::upgrade;

use hopper_fake_engine::real::is_required;
use keeper::Keeper;
use serde_json::json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// For anything that is meant to happen. Generous, since a busy machine is slow and a failure is rare.
pub const PATIENCE: Duration = Duration::from_secs(60);

/// What to ask cargo for: `--bin hopper`, or the example with the fake engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Binary {
    AsItShips,
    WithTheFake,
}

/// Makes a test of everything that an engine has to do in the built server. The function answers with a [`Rig`] and
/// whatever has to outlive it, or with `None` where the engine or Herdr's core is missing. The second argument is the
/// engine's [`AfterStop`].
#[macro_export]
macro_rules! server_tests {
    ($rig:path, $after_stop:expr) => {
        $crate::server_tests!($rig:
            five_agents_outlive_the_server_and_lose_nothing: $crate::phase_2,
            a_core_that_is_gone_is_started_and_the_agent_goes_on: $crate::comes_back,
            every_post_arrives_once_and_a_stopped_agent_goes_on:
                |rig: &$crate::Rig| $crate::phase_3(rig, $after_stop),
            an_upgrade_leaves_the_agents_working: $crate::upgrade,
            a_person_works_from_a_terminal: $crate::by_hand,
            a_workspace_shows_a_foreman_with_its_operators: $crate::in_a_workspace,
            agents_write_only_where_they_may: $crate::guards,
            checkouts_go_where_the_person_wants_them_with_what_they_named: $crate::own_folders,
        );
    };
    ($rig:path: $($name:ident: $test:expr),+ $(,)?) => {
        $(#[test]
        fn $name() {
            if let Some((rig, keep)) = $rig() {
                // The one that is named last goes first, after a failure too.
                let _keep = keep;
                let rig = rig;
                ($test)(&rig);
            }
        })+
    };
}

/// `target/debug` or `target/release`. How deep a test's own program lies below it differs between versions of cargo.
fn profile_folder() -> PathBuf {
    let own = std::env::current_exe().expect("this test's path");
    let name = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let mut above = own.ancestors();
    let found = above.find(|folder| folder.file_name().is_some_and(|its| its == name));
    found.expect("the profile's folder").to_owned()
}

impl Binary {
    /// Built once for all tests of a process. Cargo puts the file there anew each time, and a test that starts it just
    /// then would find none.
    fn path(self) -> PathBuf {
        static BUILT: Mutex<BTreeMap<Binary, PathBuf>> = Mutex::new(BTreeMap::new());
        let mut built = BUILT.lock().expect("no build failed");
        built.entry(self).or_insert_with(|| self.build()).clone()
    }

    /// Builds it, since cargo builds no binary of another crate for a test, and answers with its path.
    /// `HOPPER_TEST_BINARY` is one that is there already, such as a release.
    fn build(self) -> PathBuf {
        if let (Self::AsItShips, Some(ready)) = (self, std::env::var_os("HOPPER_TEST_BINARY")) {
            return ready.into();
        }
        let profile = profile_folder();
        let (what, path): (&[&str], _) = match self {
            Self::AsItShips => (&["--bin", "hopper"], "hopper"),
            Self::WithTheFake => (&["--examples"], "examples/fake-hopper"),
        };
        let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or("cargo".into()));
        cargo
            .args(["build", "--quiet", "--locked", "-p", "hopper"])
            .args(what)
            .arg("--target-dir")
            .arg(profile.parent().expect("the target folder"));
        if !cfg!(debug_assertions) {
            cargo.arg("--release");
        }
        assert!(cargo.status().expect("run cargo").success());
        profile.join(path)
    }
}

/// Whether the core is installed. `HOPPER_REQUIRE_CORE=1` makes a no a failure.
fn has_core() -> bool {
    let found = Command::new("herdr-core").arg("--version").output();
    let found = found.is_ok_and(|out| out.status.success());
    assert!(
        found || !is_required("HOPPER_REQUIRE_CORE"),
        "a core is required and there is no herdr-core"
    );
    if !found {
        eprintln!("skipped: herdr-core is not installed");
    }
    found
}

/// Everything one run needs. Dropping it stops the core and removes the folders, and so does the end of the test's own
/// process.
pub struct Rig {
    /// Short and temporary, for the core and for whatever a test needs.
    pub folder: PathBuf,
    /// Where Hopper keeps its files.
    home: PathBuf,
    /// The worksite that the agents work in.
    pub repository: PathBuf,
    env: BTreeMap<String, String>,
    program: PathBuf,
    keeper: Keeper,
}

impl Rig {
    /// `None` where the core is not installed. `HOPPER_REQUIRE_CORE=1` makes that a failure instead.
    ///
    /// The settings name `engine` for every role, so that no test runs on whichever is the default.
    /// `env` is laid over a home of the rig's own, for an engine that needs one with its settings in it.
    pub fn new(binary: Binary, engine: &str, env: &[(String, String)]) -> Option<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        if !has_core() {
            return None;
        }
        let program = binary.path();
        // Short, because a socket's path may have 103 bytes on macOS.
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("hr{}-{n}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let folder = folder.canonicalize().expect("a real path");
        let sub = |name: &str| {
            let path = folder.join(name);
            std::fs::create_dir_all(&path).expect("a folder");
            path.display().to_string()
        };
        let mut all = BTreeMap::from([
            ("PATH".to_owned(), std::env::var("PATH").expect("a PATH")),
            ("SHELL".to_owned(), "/bin/sh".to_owned()),
            ("HOME".to_owned(), sub("h")),
            ("XDG_STATE_HOME".to_owned(), sub("s")),
            ("XDG_CONFIG_HOME".to_owned(), sub("c")),
            ("XDG_DATA_HOME".to_owned(), sub("d")),
            ("XDG_CACHE_HOME".to_owned(), sub("e")),
        ]);
        all.extend(env.iter().cloned());
        // systemd is reached through the user's own one. The core's name keeps it apart from any other there.
        let runtime = std::env::var("XDG_RUNTIME_DIR").ok();
        let runtime = runtime.filter(|_| cfg!(target_os = "linux"));
        let name = match &runtime {
            Some(_) => folder.file_name().expect("a name").to_string_lossy(),
            None => "t".into(),
        };
        let name = name.into_owned();
        all.extend([
            ("TMPDIR".to_owned(), sub("t")),
            (
                "XDG_RUNTIME_DIR".to_owned(),
                runtime.unwrap_or_else(|| sub("r")),
            ),
            ("HC_SESSION".to_owned(), name),
        ]);
        // A session keeps the address it was started with, so the server has to come back on the same one.
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|free| free.local_addr())
            .expect("a free port")
            .port();
        let engines = json!({"foreman": engine, "operator": engine, "checker": engine});
        let settings = json!({"port": port, "engines": engines}).to_string();
        // Not in a temporary folder, where every agent may write.
        let lasting = profile_folder()
            .with_file_name("tmp")
            .join(folder.file_name().expect("a name"));
        let [home, repository] = ["home", "repository"].map(|name| {
            let path = lasting.join(name);
            std::fs::create_dir_all(&path).expect("a folder");
            path.canonicalize().expect("a real path")
        });
        std::fs::create_dir_all(home.join("config")).expect("a folder");
        std::fs::write(home.join("config/settings.json"), settings).expect("settings");
        all.insert("HOPPER_HOME".to_owned(), home.display().to_string());
        // The files of a login shell may set `PATH` afresh, and the server starts the core with what that shell knows.
        let login = Path::new(&all["HOME"]);
        std::fs::create_dir_all(login).expect("a folder");
        let profile = login.join(".profile");
        std::fs::write(profile, format!("PATH='{}'\n", all["PATH"])).expect("a file");
        let both = home.parent().expect("the folder of both");
        let keeper = Keeper::start(&all, &[&folder, both]);
        let rig = Self {
            folder,
            home,
            repository,
            env: all,
            program,
            keeper,
        };
        rig.git(&rig.repository, &["init", "-q", "-b", "main"]);
        std::fs::write(rig.repository.join("a.txt"), "one\n").expect("a file");
        rig.git(&rig.repository, &["add", "-A"]);
        rig.git(&rig.repository, &["commit", "-q", "-m", "first"]);
        Some(rig)
    }

    /// Changes what the person has set. The server reads that when it starts.
    fn set(&self, name: &str, value: &serde_json::Value) {
        let file = self.home.join("config/settings.json");
        let text = std::fs::read_to_string(&file).expect("settings");
        let mut all: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        all[name] = value.clone();
        std::fs::write(file, all.to_string()).expect("settings");
    }

    /// The foreman's own checkout, while there is one floor.
    fn floor_folder(&self) -> Option<PathBuf> {
        let name = self.repository.file_name().expect("a name");
        let copies = std::fs::read_dir(self.home.join("state/copies").join(name)).ok()?;
        let paths = copies.map(|entry| entry.expect("one").path());
        let is_a_floors = |path: &PathBuf| {
            let name = path.file_name().expect("a name").to_string_lossy();
            name.starts_with("floor-") && path.is_dir()
        };
        let found: Vec<_> = paths.filter(is_a_floors).collect();
        assert!(
            found.len() < 2,
            "one floor and more than one checkout: {found:?}"
        );
        found.into_iter().next()
    }

    fn command(&self, program: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut command = Command::new(program);
        command
            .env_clear()
            .envs(&self.env)
            .current_dir(&self.folder);
        command
    }

    fn core(&self, what: &str) -> serde_json::Value {
        let out = self
            .command("herdr-core")
            .args(["server", what, "--json"])
            .output();
        let out = out.expect("run the core");
        assert!(out.status.success(), "server {what}: {out:?}");
        serde_json::from_slice(&out.stdout).expect("JSON")
    }

    pub fn git(&self, folder: &Path, args: &[&str]) -> String {
        let out = self
            .command("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.net"])
            .args(args)
            .current_dir(folder)
            .output()
            .expect("run git");
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8(out.stdout).expect("text")
    }

    /// Types a line at the terminal of this name, as somebody who is attached to it would.
    fn types_to(&self, name: &str, line: &str) {
        let out = self
            .command("herdr-core")
            .args(["send", name, line])
            .output();
        let out = out.expect("run the core");
        assert!(out.status.success(), "send to {name}: {out:?}");
    }

    pub fn serve(&self) -> Server {
        let server = Server::start(self.command(&self.program), &self.home);
        self.keeper.minds(server.pid().expect("its process id"));
        server
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let stopped = self.keeper.finish();
        if !std::thread::panicking() {
            assert!(stopped, "the core did not stop");
        }
    }
}

/// Looks until there is an answer.
pub fn until<T>(what: &str, look: impl FnMut() -> Option<T>) -> T {
    until_or(what, look, String::new)
}

/// The same, with something to say about it when it never comes.
fn until_or<T>(what: &str, mut look: impl FnMut() -> Option<T>, explain: impl Fn() -> String) -> T {
    let end = Instant::now() + PATIENCE;
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(Instant::now() < end, "{what} never came\n{}", explain());
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The programs that work in this very folder, by process id.
pub fn programs_in(folder: &Path) -> Vec<u32> {
    let mut found = Vec::new();
    if cfg!(target_os = "linux") {
        for entry in std::fs::read_dir("/proc").expect("/proc").flatten() {
            let pid = entry.file_name().to_string_lossy().parse();
            let cwd = std::fs::read_link(entry.path().join("cwd"));
            if let (Ok(pid), Ok(cwd)) = (pid, cwd)
                && cwd == folder
            {
                found.push(pid);
            }
        }
    } else {
        // It exits with 1 whenever it could not look at something.
        let out = Command::new("lsof")
            .args(["-w", "-d", "cwd", "-Fpn"])
            .output();
        let out = out.expect("run lsof");
        let mut pid = 0;
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            if let Some(number) = line.strip_prefix('p') {
                pid = number.parse().expect("a process id");
            } else if line
                .strip_prefix('n')
                .is_some_and(|cwd| Path::new(cwd) == folder)
            {
                found.push(pid);
            }
        }
    }
    found.sort_unstable();
    found
}

/// The same, once none came or went for a moment. A git of the agent or of the server is soon gone.
pub fn lasting_programs_in(folder: &Path) -> Vec<u32> {
    let mut before = programs_in(folder);
    until("programs that stay", || {
        std::thread::sleep(Duration::from_millis(500));
        let now = programs_in(folder);
        let is_same = now == before;
        before.clone_from(&now);
        is_same.then_some(now)
    })
}

/// As a crash would, or somebody else's `kill -9`. One that ended by itself meanwhile, such as a git of the server, is
/// as gone as it should be.
pub fn kill(pids: &[u32]) {
    let signal = |name: &str, pid: &u32| {
        let mut kill = Command::new("kill");
        kill.args([name, &pid.to_string()]).stderr(Stdio::null());
        kill.status().expect("run kill").success()
    };
    assert!(!pids.is_empty(), "nothing to kill");
    for pid in pids {
        assert!(
            signal("-9", pid) || !signal("-0", pid),
            "{pid} was not killed"
        );
    }
}
