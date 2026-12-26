//! What a test started ends when the test is killed, which leaves it no time to clean up.

use crate::{Binary, Rig, has_core, kill, until};
use serde_json::{Value, json};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const FOLDER: &str = "HOPPER_TEST_FOLDER";

/// These processes and all that they started, with everything that those started.
fn with_descendants(mut pids: Vec<u32>) -> Vec<u32> {
    let out = Command::new("ps").args(["-axo", "pid=,ppid="]).output();
    let out = String::from_utf8(out.expect("run ps").stdout).expect("text");
    let all: Vec<(u32, u32)> = out
        .lines()
        .map(|line| {
            let mut ids = line.split_whitespace().map(|id| id.parse().expect("an id"));
            (ids.next().expect("a pid"), ids.next().expect("a parent"))
        })
        .collect();
    let mut next = 0;
    while let Some(&parent) = pids.get(next) {
        let children = all.iter().filter(|(_, its)| *its == parent);
        pids.extend(children.map(|(pid, _)| pid));
        next += 1;
    }
    pids
}

fn runs(pid: u32) -> bool {
    let out = Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .expect("run ps");
    out.status.success() && !out.stdout.starts_with(b"Z")
}

/// Only does something when the test below starts it, as the run that will be killed.
#[test]
fn the_run_that_is_killed() {
    let Some(folder) = std::env::var_os(FOLDER) else {
        return;
    };
    // It is in a process group of its own, so nobody who ends the test below ends this too. That one holds the other end
    // of the input, which closes with it.
    std::thread::spawn(|| {
        let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
        Command::new("/bin/sh")
            .args(["-c", "kill -s KILL 0"])
            .status()
    });
    let rig = Rig::new(Binary::WithTheFake, "fake", &[]).expect("a core");
    let server = rig.serve();
    let floor = server.open_floor(&rig.repository);
    floor.reaches(&["idle", "done"]);
    let core = serde_json::from_value(rig.core("status")["pid"].clone()).expect("its pid");
    let pids = with_descendants(vec![core, server.pid().expect("its pid")]);
    let started = json!({"pids": pids, "folders": [rig.folder, rig.home]});
    let folder = Path::new(&folder);
    std::fs::write(folder.join("written"), started.to_string()).expect("write");
    std::fs::rename(folder.join("written"), folder.join("started")).expect("rename");
    std::thread::sleep(Duration::from_secs(60));
}

#[test]
fn a_killed_run_leaves_no_process_and_no_folder() {
    if !has_core() {
        return;
    }
    let folder = std::env::temp_dir().join(format!("hopper-killed-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let mut run = Command::new(std::env::current_exe().expect("this test"))
        .args(["--exact", "killed::the_run_that_is_killed"])
        .env(FOLDER, &folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .process_group(0)
        .spawn()
        .expect("start it");
    let started: Value = until("a run with an agent", || {
        assert!(run.try_wait().expect("look").is_none(), "it ended early");
        let text = std::fs::read(folder.join("started")).ok()?;
        Some(serde_json::from_slice(&text).expect("JSON"))
    });
    let pids: Vec<u32> = serde_json::from_value(started["pids"].clone()).expect("pids");
    // The core, what holds its terminals, the agent's program in one of them, its engine, and the server.
    assert!(pids.len() >= 5 && pids.iter().all(|pid| runs(*pid)));

    // Some end the process group, and others every descendant.
    let descendants = with_descendants(vec![run.id()]);
    let group = format!("-{}", run.id());
    let killed = Command::new("kill")
        .args(["-s", "KILL", "--", &group])
        .status();
    assert!(killed.expect("run kill").success());
    kill(&descendants);
    run.wait().expect("wait");

    let folders: Vec<String> = serde_json::from_value(started["folders"].clone()).expect("paths");
    let end = Instant::now() + Duration::from_secs(20);
    let (mut left, mut kept) = (pids, folders);
    while !(left.is_empty() && kept.is_empty()) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
        left.retain(|pid| runs(*pid));
        kept.retain(|path| Path::new(path).exists());
    }
    // A failure leaves nothing behind either.
    if !left.is_empty() {
        kill(&left);
    }
    std::fs::remove_dir_all(&folder).expect("clean up");
    assert_eq!((left, kept), (vec![], vec![]), "what the run left");
}
