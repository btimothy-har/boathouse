//! The launcher as a real program.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

fn hold(script: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_boathouse-hold"));
    command.args(["/bin/sh", "-c", script]);
    command
}

#[test]
fn the_exit_code_comes_through() {
    let code = |script| hold(script).status().unwrap().code();
    assert_eq!(code("exit 0"), Some(0));
    assert_eq!(code("exit 42"), Some(42));
    assert_eq!(code("kill -9 $$"), Some(137));
    let missing = Command::new(env!("CARGO_BIN_EXE_boathouse-hold"))
        .arg("/no/such/program")
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(127));
}

#[test]
fn the_engine_gets_boathouses_environment_and_no_other() {
    let out = hold("env")
        .env_clear()
        .envs([
            ("BOATHOUSE_ENV", "PATH,MINE"),
            ("PATH", "/usr/bin:/bin"),
            ("MINE", "1"),
            ("THEIRS", "2"),
            ("TMUX", "3"),
            ("TERM", "xterm"),
            ("HC_TERMINAL_ID", "t1"),
        ])
        .output()
        .unwrap();
    let out = String::from_utf8(out.stdout).unwrap();
    let has = |name: &str| out.lines().any(|line| line.starts_with(name));
    for name in ["PATH=", "MINE=1", "TERM=xterm", "HC_TERMINAL_ID=t1"] {
        assert!(has(name), "{name} is missing:\n{out}");
    }
    for name in ["THEIRS=", "TMUX=", "BOATHOUSE_ENV="] {
        assert!(!has(name), "{name} came through:\n{out}");
    }
}

#[test]
fn a_signal_reaches_the_engine_and_nothing_it_started_is_left() {
    // The engine ends in its own way when asked, and leaves a child that would go on.
    let mut held = hold("trap 'exit 7' TERM; sleep 300 & echo $!; while :; do sleep 0.05; done")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut child = String::new();
    BufReader::new(held.stdout.take().unwrap())
        .read_line(&mut child)
        .unwrap();
    let sent = Command::new("kill")
        .args(["-TERM", &held.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success());
    assert_eq!(held.wait().unwrap().code(), Some(7));
    let gone = (0..100).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(20));
        // A dead process that nobody has waited for yet is `Z`.
        let ps = Command::new("ps")
            .args(["-o", "stat=", "-p", child.trim()])
            .output()
            .unwrap();
        let stat = String::from_utf8(ps.stdout).unwrap();
        stat.trim().is_empty() || stat.trim().starts_with('Z')
    });
    assert!(gone, "the engine's child is still running");
}
