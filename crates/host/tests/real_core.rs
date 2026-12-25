//! The terminals module against a real `herdr-core`, one of its own and never the one that is running.
//!
//! Skipped where the core is not installed. `BOATHOUSE_REQUIRE_CORE=1` makes that a failure instead.

use boathouse_domain::SessionId;
use boathouse_host::run::{CommandOutput, CommandRunner, RunOptions};
use boathouse_host::terminals::{
    End, Key, News, Session, Start, State, TerminalError, Terminals, Wait, Watch, core_socket,
};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

struct Core {
    folder: PathBuf,
    env: BTreeMap<String, String>,
}

impl Core {
    fn start(name: &str) -> Option<Self> {
        let found = Command::new("herdr-core").arg("--version").output();
        if !found.is_ok_and(|out| out.status.success()) {
            let required = std::env::var_os("BOATHOUSE_REQUIRE_CORE").is_some();
            assert!(
                !required,
                "BOATHOUSE_REQUIRE_CORE is set and there is no herdr-core"
            );
            eprintln!("skipped: herdr-core is not installed");
            return None;
        }
        // Short, because a socket's path may have 103 bytes on macOS.
        let folder = std::env::temp_dir().join(format!("{name}{}", std::process::id()));
        let mut env = BTreeMap::from([
            ("PATH".to_owned(), std::env::var("PATH").unwrap()),
            ("SHELL".to_owned(), "/bin/sh".to_owned()),
            ("HC_SESSION".to_owned(), "t".to_owned()),
            ("FROM_THE_CORE".to_owned(), "1".to_owned()),
        ]);
        for (var, sub) in [
            ("HOME", "h"),
            ("TMPDIR", "t"),
            ("XDG_STATE_HOME", "s"),
            ("XDG_CONFIG_HOME", "c"),
            ("XDG_DATA_HOME", "d"),
            ("XDG_CACHE_HOME", "e"),
            ("XDG_RUNTIME_DIR", "r"),
        ] {
            let sub = folder.join(sub);
            std::fs::create_dir_all(&sub).unwrap();
            env.insert(var.to_owned(), sub.to_str().unwrap().to_owned());
        }
        let core = Self { folder, env };
        core.server("start");
        Some(core)
    }

    fn server(&self, what: &str) {
        let out = Command::new("herdr-core")
            .env_clear()
            .envs(&self.env)
            .current_dir(&self.folder)
            .args(["server", what])
            .output()
            .unwrap();
        assert!(out.status.success(), "server {what}: {out:?}");
    }

    fn terminals(&self, owner: &str) -> Terminals {
        let socket = core_socket(|name| self.env.get(name).map(Into::into)).unwrap();
        let hold = env!("CARGO_BIN_EXE_boathouse-hold").to_owned();
        Terminals::new(socket, owner, vec![hold])
    }

    fn run(&self, terminals: &Terminals, id: &SessionId, script: &str) {
        let env = BTreeMap::from([("PATH".into(), "/usr/bin:/bin".into())]);
        let program = ["/bin/sh".into(), "-c".into(), script.into()];
        let start = Start {
            name: "boat-swift",
            session: id,
            program: &program,
            cwd: &self.folder,
            env: &env,
        };
        terminals.start(&start).unwrap();
        assert_eq!(terminals.start(&start), Err(TerminalError::AlreadyStarted));
    }
}

/// Runs a command as this core's person, and never as the one who runs the tests: that would be about their core.
impl CommandRunner for Core {
    fn run(&self, program: &str, args: &[&str], options: RunOptions<'_>) -> CommandOutput {
        let out = Command::new(program)
            .env_clear()
            .envs(&self.env)
            .envs(options.env.iter().map(|(name, value)| (name, value)))
            .args(args)
            .output()
            .unwrap();
        CommandOutput {
            code: out.status.code().unwrap(),
            stdout: String::from_utf8(out.stdout).unwrap(),
            stderr: String::from_utf8(out.stderr).unwrap(),
        }
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.server("stop");
        } else {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.server("stop")));
        }
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// The news up to the one that `wanted` picks.
fn until<T>(watch: &Watch, mut wanted: impl FnMut(&News) -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(20);
    let mut seen = Vec::new();
    while Instant::now() < end {
        if let Some(news) = watch.next(Duration::from_millis(200)) {
            if let Some(found) = wanted(&news) {
                return found;
            }
            seen.push(news);
        }
    }
    panic!("it never came. Instead: {seen:#?}");
}

fn reaches(watch: &Watch, id: &SessionId, state: &State) {
    until(watch, |news| match news {
        News::One(session) if session.id == *id && session.state == *state => Some(()),
        _ => None,
    });
}

fn shows(terminals: &Terminals, id: &SessionId, text: &str) -> String {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let screen = terminals.screen(id).unwrap();
        if screen.contains(text) {
            return screen;
        }
        assert!(Instant::now() < end, "{text:?} never showed:\n{screen}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

const SAY: &str = r#"say() { printf '\033]7501;app=x:state=%s\007' "$1"; }; "#;

#[test]
fn sessions_live_report_and_end_in_a_real_core() {
    let Some(core) = Core::start("bc") else {
        return;
    };
    let terminals = core.terminals("one");
    let watch = terminals.watch();
    assert_eq!(until(&watch, |news| Some(news.clone())), News::All(vec![]));

    // It says what it does, waits for a line, and says what it read.
    let talks = SessionId::mint(1);
    let script = format!("{SAY} say working; read line; echo \"read=$line\"; say done; read more");
    core.run(&terminals, &talks, &script);
    reaches(&watch, &talks, &State::Working);
    terminals.type_line(&talks, "read your posts").unwrap();
    reaches(&watch, &talks, &State::Done);
    shows(&terminals, &talks, "read=read your posts");
    terminals.press(&talks, Key::Enter).unwrap();
    reaches(&watch, &talks, &State::Gone(End::Exited(0)));
    assert_eq!(
        terminals.press(&talks, Key::Enter),
        Err(TerminalError::HasEnded)
    );
    shows(&terminals, &talks, "read=read your posts");

    // Nothing in a session can ask a person anything, and the core's own environment stays out.
    let asks = SessionId::mint(2);
    core.run(
        &terminals,
        &asks,
        "(read x </dev/tty) 2>&1; echo \"asked=$? env=$FROM_THE_CORE.\"; exit 3",
    );
    reaches(&watch, &asks, &State::Gone(End::Exited(3)));
    let screen = shows(&terminals, &asks, "env=.");
    assert!(!screen.contains("asked=0"), "{screen}");

    // A blocked engine says what it waits for.
    let waits = SessionId::mint(3);
    let blocked =
        r"printf '\033]7501;app=x:state=blocked:kind=question:msg=V2hpY2ggb25lPw==\007'; read x";
    core.run(&terminals, &waits, blocked);
    let (on, line) = until(&watch, |news| match news {
        News::One(Session {
            state: State::Blocked { on, line },
            ..
        }) => Some((*on, line.clone())),
        _ => None,
    });
    assert_eq!(on, Wait::Question);
    assert_eq!(line, "Which one?");
    assert_eq!(
        terminals.type_line(&waits, "x"),
        Err(TerminalError::IsBlocked)
    );
    terminals.end(&waits).unwrap();
    reaches(&watch, &waits, &State::Gone(End::Killed));
    terminals.end(&waits).unwrap();
    assert_eq!(terminals.screen(&waits), Err(TerminalError::NoSuchSession));
}

#[test]
fn sessions_outlive_the_server_and_a_restart_of_the_core() {
    let Some(core) = Core::start("bd") else {
        return;
    };
    let ids: Vec<SessionId> = (1..=5).map(SessionId::mint).collect();
    let script = format!("{SAY} say idle; while :; do sleep 0.2; done");
    std::thread::scope(|scope| {
        for id in &ids {
            scope.spawn(|| core.run(&core.terminals("one"), id, &script));
        }
    });
    let stranger = SessionId::mint(6);
    core.run(&core.terminals("two"), &stranger, &script);

    // A server that has just started knows nothing but its name, and finds all of its own.
    let terminals = core.terminals("one");
    let found = |sessions: &[Session]| {
        let mut found: Vec<SessionId> = sessions.iter().map(|s| s.id.clone()).collect();
        found.sort();
        found
    };
    assert_eq!(found(&terminals.list().unwrap()), ids);
    terminals.end(&stranger).unwrap();
    assert_eq!(core.terminals("two").list().unwrap().len(), 1);

    let watch = terminals.watch();
    until(&watch, |news| matches!(news, News::All(_)).then_some(()));
    core.server("restart");
    until(&watch, |news| (*news == News::Lost).then_some(()));
    let again = until(&watch, |news| match news {
        News::All(all) => Some(all.clone()),
        _ => None,
    });
    assert_eq!(found(&again), ids);
    assert!(
        again.iter().all(|s| !matches!(s.state, State::Gone(_))),
        "{again:?}"
    );

    std::thread::scope(|scope| {
        for id in &ids {
            scope.spawn(|| terminals.end(id).unwrap());
        }
    });
    assert_eq!(terminals.list(), Ok(vec![]));
}

#[test]
fn a_core_is_started_once_and_one_that_runs_is_left_alone() {
    let Some(core) = Core::start("w") else {
        return;
    };
    let terminals = core.terminals("us");
    let wake = || terminals.wake(&core, || Ok(vec![("THEIRS".into(), "1".into())]));
    let pid = || {
        let out = CommandRunner::run(
            &core,
            "herdr-core",
            &["server", "status", "--json"],
            RunOptions::default(),
        );
        let status: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
        status["pid"].as_u64().unwrap()
    };
    let first = pid();
    let id = SessionId::parse("run_00000000000000aa").unwrap();
    Core::run(&core, &terminals, &id, "echo here; sleep 100");
    shows(&terminals, &id, "here");
    wake().unwrap();
    assert_eq!(pid(), first);
    shows(&terminals, &id, "here");
    terminals.end(&id).unwrap();

    core.server("stop");
    assert_eq!(terminals.list(), Err(TerminalError::NoCore));
    let watch = terminals.watch();
    until(&watch, |news| (*news == News::Lost).then_some(()));
    std::thread::scope(|scope| {
        let all: Vec<_> = (0..4).map(|_| scope.spawn(wake)).collect();
        for one in all {
            one.join().unwrap().unwrap();
        }
    });
    until(&watch, |news| matches!(news, News::All(_)).then_some(()));
    let second = pid();
    assert_ne!(second, first);
    wake().unwrap();
    assert_eq!(pid(), second);
}
