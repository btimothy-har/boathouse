//! Each of these fails when its guard is gone. The core is a stand-in, so that nothing here can reach a real one.

use crate::apart::{Apart, check, check_port};
use std::collections::BTreeMap;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("ha{}-{n}", std::process::id()));
        for sub in ["own/home/config", "theirs"] {
            std::fs::create_dir_all(path.join(sub)).expect("a folder");
        }
        symlink(path.join("theirs"), path.join("own/link")).expect("a link");
        Self(path)
    }

    fn path(&self, sub: &str) -> String {
        self.0.join(sub).display().to_string()
    }

    fn apart(&self) -> Apart {
        let own = self.0.join("own");
        Apart::new(&own, &own.join("home"), &[], &[])
    }

    /// What would lead a program to the person's: a variable, and its value. An empty one is missing.
    fn ways_out(&self) -> Vec<(&'static str, String)> {
        let mut all = vec![
            ("HC_SESSION", String::new()),
            ("HC_SESSION", "default".to_owned()),
        ];
        for name in ["HOME", "XDG_STATE_HOME", "XDG_RUNTIME_DIR", "HOPPER_HOME"] {
            all.push((name, String::new()));
            for sub in [
                "theirs",
                "own/link",
                "own/../theirs",
                "own/gone/../../theirs",
            ] {
                all.push((name, self.path(sub)));
            }
        }
        all
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_program_inherits_only_what_is_written_down() {
    let folder = Folder::new();
    let out = folder.apart().command("/usr/bin/env").output();
    let out = String::from_utf8(out.expect("run env").stdout).expect("text");
    let names: Vec<_> = out
        .lines()
        .filter_map(|line| line.split_once('='))
        .collect();
    let known = [
        "HC_SESSION",
        "HOME",
        "HOPPER_HOME",
        "PATH",
        "SHELL",
        "TMPDIR",
        "XDG_CACHE_HOME",
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_RUNTIME_DIR",
        "XDG_STATE_HOME",
    ];
    // Every test has more than these from cargo, so this would see an environment that is passed on.
    assert!(std::env::vars_os().any(|(name, _)| !known.iter().any(|one| name == *one)));
    for (name, value) in names {
        // macOS adds it to every program.
        if name == "__CF_USER_TEXT_ENCODING" {
            continue;
        }
        assert!(known.contains(&name), "{name} was inherited");
        let is_place = !["HC_SESSION", "PATH", "SHELL"].contains(&name);
        assert!(
            !is_place || value.starts_with(&folder.path("own")),
            "{name}={value}"
        );
    }
}

#[test]
fn an_environment_that_leads_to_the_person_is_refused() {
    let folder = Folder::new();
    let own = [folder.0.join("own")];
    let good = folder.apart().vars().clone();
    assert_eq!(check(&good, &own), Ok(()));
    let more = [
        ("SHELL", String::new()),
        ("HC_SOCKET", folder.path("theirs/core.sock")),
        ("HC_TERMINAL_SOCKET", folder.path("own/core.sock")),
        ("HC_TERMINAL_ID", "one".to_owned()),
        ("XDG_CONFIG_HOME", folder.path("theirs")),
    ];
    for (name, value) in folder.ways_out().into_iter().chain(more) {
        let mut vars = good.clone();
        vars.insert(name.to_owned(), value.clone());
        let why = check(&vars, &own).expect_err(&format!("{name}={value}"));
        assert!(
            why.contains(name) && why.contains("Take the environment from"),
            "{why}"
        );
    }
}

#[test]
#[should_panic(expected = "this test could reach what is the person's: HOME")]
fn no_program_can_be_started_in_a_home_that_is_not_the_tests() {
    let folder = Folder::new();
    let _ = folder.apart().with(&[("HOME", &folder.path("theirs"))]);
}

/// The keeper refuses a folder that is not there, and an engine may name one that it would make itself.
#[test]
fn the_places_that_an_engine_names_are_made_when_they_are_the_tests() {
    let folder = Folder::new();
    let own = folder.0.join("own");
    let state = |sub: &str| [("XDG_STATE_HOME".to_owned(), folder.path(sub))];
    let _ = Apart::new(&own, &own.join("home"), &[], &state("own/engine/state"));
    assert!(own.join("engine/state").is_dir());
    let refused = std::panic::catch_unwind(|| {
        Apart::new(&own, &own.join("home"), &[], &state("theirs/state"))
    });
    assert!(refused.is_err() && !folder.0.join("theirs/state").exists());
}

/// Linux has the person's own folder for sockets there, because systemd needs it.
#[test]
fn a_core_beside_the_persons_has_a_name_of_the_tests() {
    let folder = Folder::new();
    let own = [folder.0.join("own")];
    let mut vars = folder.apart().vars().clone();
    vars.insert("XDG_RUNTIME_DIR".to_owned(), folder.path("theirs"));
    for (session, is_fine) in [
        ("t", false),
        ("default", false),
        ("own", true),
        ("own-b", true),
    ] {
        vars.insert("HC_SESSION".to_owned(), session.to_owned());
        let is_fine = is_fine && cfg!(target_os = "linux");
        assert_eq!(check(&vars, &own).is_ok(), is_fine, "{session}");
    }
}

#[test]
fn settings_without_a_port_of_their_own_are_refused() {
    let folder = Folder::new();
    let home = folder.0.join("own/home");
    let port = |settings: &str| {
        std::fs::write(home.join("config/settings.json"), settings).expect("write");
        check_port(&home)
    };
    assert!(
        check_port(&home)
            .expect_err("no file")
            .contains("or 0 for any")
    );
    for settings in ["{}", r#"{"hosts": []}"#, r#"{"port": 7430}"#] {
        assert!(port(settings).is_err(), "{settings}");
    }
    // The server itself refuses the last one.
    for settings in [r#"{"port": 0}"#, r#"{"port": 7000}"#, "{"] {
        assert_eq!(port(settings), Ok(()), "{settings}");
    }
}

#[test]
#[should_panic(expected = "this test's server could take port 7430")]
fn hopper_is_not_started_on_the_usual_port() {
    let _ = Folder::new().apart().hopper("/bin/echo");
}

/// Runs the keeper to its end, with a stand-in for the core that writes down each call.
fn keep(folder: &Folder, vars: &BTreeMap<String, String>, core: &Path) -> Output {
    Command::new("/bin/sh")
        .args(["-c", include_str!("../keeper.sh"), "keeper"])
        .arg(core)
        .arg(folder.0.join("own"))
        .env_clear()
        .envs(vars)
        .stdin(Stdio::null())
        .output()
        .expect("run the keeper")
}

#[test]
fn the_keeper_refuses_what_leads_to_the_person() {
    let folder = Folder::new();
    let core = folder.0.join("core");
    let called = folder.0.join("called");
    // One that ran until it was stopped once.
    let script = format!(
        "#!/bin/sh\necho \"$2\" >>'{0}'\n[ \"$2\" = stop ] || exit 0\n\
         [ \"$(grep -c stop '{0}')\" = 1 ] && echo '\"stopped\":true' || echo '\"stopped\":false'\n",
        called.display()
    );
    std::fs::write(&core, script).expect("write");
    std::fs::set_permissions(&core, PermissionsExt::from_mode(0o755)).expect("make it run");
    let good = folder.apart().vars().clone();
    let more = [("HC_SOCKET", folder.path("own/core.sock"))];
    for (name, value) in folder.ways_out().into_iter().chain(more) {
        // A test without a server has none.
        if name == "HOPPER_HOME" && value.is_empty() {
            continue;
        }
        let mut vars = good.clone();
        vars.insert(name.to_owned(), value.clone());
        let out = keep(&folder, &vars, &core);
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{name}={value}");
        assert!(
            said.contains(name) && said.contains("Start it through"),
            "{said}"
        );
        assert!(!called.exists(), "{name}={value} called the core");
        assert!(
            folder.0.join("own").exists(),
            "{name}={value} removed something"
        );
    }
    // The same with nothing wrong, which shows that the stand-in would have told.
    let out = keep(&folder, &good, &core);
    assert_eq!(String::from_utf8_lossy(&out.stdout), "ready\nstopped\n");
    let calls = std::fs::read_to_string(&called).expect("calls");
    assert_eq!(calls, "start\nstop\nstop\n");
    assert!(!folder.0.join("own").exists());
}
