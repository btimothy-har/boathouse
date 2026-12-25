use crate::server::Agent;
use crate::{Rig, Server, kill, programs_in, until};
use boathouse_fake_engine::{Script, Step};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

const NAMES: [&str; 5] = ["avocet", "bittern", "curlew", "dunlin", "eider"];
const READY: &[&str] = &["idle", "done"];

/// Phase 2's test in docs/plan.md: starts five agents at once in one repository, kills one, restarts the server and takes
/// the rest back, and closes one with unsaved work.
pub fn phase_2(rig: &Rig) {
    let server = rig.serve();
    let dock = server.open_dock(&rig.repository);
    dock.reaches(READY);
    let boats: Vec<Agent<'_>> = thread::scope(|scope| {
        let server = &server;
        let open = |name| scope.spawn(move || server.open_boat(&rig.repository, name));
        let opening = NAMES.map(open);
        opening.map(|boat| boat.join().expect("a boat")).into()
    });
    let ids: Vec<String> = boats.iter().map(|boat| boat.id.clone()).collect();
    for boat in &boats {
        boat.reaches(READY);
    }
    let folders: Vec<PathBuf> = boats.iter().map(Agent::folder).collect();
    assert_eq!(folders.iter().collect::<BTreeSet<_>>().len(), 5);
    let hello = |n: usize| format!("hello from {}", NAMES[n]);
    thread::scope(|scope| {
        for (n, boat) in boats.iter().enumerate() {
            scope.spawn(move || boat.answers(&hello(n)));
        }
    });
    let running: Vec<Vec<u32>> = folders.iter().map(|f| programs_in(f)).collect();
    assert!(running.iter().all(|pids| !pids.is_empty()), "{running:?}");

    // The first has work that nobody saved, the second dies, and the third is busy when the server dies.
    let unsaved = Step::Write(folders[0].join("unsaved.txt"));
    let post = boats[0].tell(&Script::then_say([unsaved], "written"));
    boats[0].progress(post, "answered");
    kill(&running[1]);
    let ended = until("the end", || {
        let now = boats[1].now();
        now["why"].as_str().map(str::to_owned)
    });
    assert!(!ended.is_empty());
    let busy = boats[2].tell(&Script::then_say([Step::Wait(3000)], "worked through"));
    boats[2].progress(busy, "taken");
    server.kill();
    // The fourth dies while nobody looks.
    kill(&running[3]);
    // Long enough for the turn to end with nobody there to hear it.
    thread::sleep(Duration::from_secs(4));

    let server = rig.serve();
    let boats: Vec<Agent<'_>> = ids.iter().map(|id| server.agent(id)).collect();
    boats[2].progress(busy, "answered");
    boats[2].said_once("worked through");
    until("the end of the fourth", || {
        (boats[3].now()["state"] == "ended").then_some(())
    });
    for n in [0, 2, 4] {
        boats[n].reaches(READY);
        assert_eq!(programs_in(&folders[n]), running[n], "it was left alone");
        boats[n].answers(&format!("still here, {}", NAMES[n]));
    }
    server.agent(&dock_id(&server)).answers("the dock too");

    // Both that died go on where they were.
    for n in [1, 3] {
        boats[n].act("/restart");
        boats[n].reaches(READY);
        assert_eq!(boats[n].folder(), folders[n]);
        boats[n].answers(&format!("back again, {}", NAMES[n]));
        let whole = serde_json::to_string(&boats[n].transcript()).expect("JSON");
        assert!(whole.contains(&hello(n)), "{whole}");
    }

    close_with_unsaved_work(rig, &boats[0], &folders[0]);
    boats[4].answers("nobody else noticed");
    for boat in &boats[1..] {
        assert_eq!(boat.act("/close")["state"], "closed");
    }
    let of_the_dock = rig.dock_folder().expect("the dock's checkout");
    assert!(!programs_in(&of_the_dock).is_empty(), "it works there");
    let dock = server.agent(&dock_id(&server));
    dock.act("/restart");
    dock.reaches(READY);
    assert_eq!(rig.dock_folder().as_ref(), Some(&of_the_dock));
    dock.answers("in the same folder");
    std::fs::write(rig.repository.join("merged.txt"), "new").expect("a file");
    rig.git(&rig.repository, &["add", "merged.txt"]);
    rig.git(&rig.repository, &["commit", "-q", "-m", "merged"]);
    dock.answers("its checkout follows");
    until("the new commit", || {
        of_the_dock.join("merged.txt").exists().then_some(())
    });
    dock.act("/close");
    assert_eq!(rig.dock_folder(), None);
    for folder in folders.iter().chain([&rig.repository, &of_the_dock]) {
        assert_eq!(programs_in(folder), Vec::<u32>::new());
    }
}

fn dock_id(server: &Server) -> String {
    let all = server.get("/api/v1/agents");
    let dock = &all["agents"][0]["person"];
    assert_eq!(dock["kind"], "dockmaster");
    dock["agent_id"].as_str().expect("an id").to_owned()
}

fn close_with_unsaved_work(rig: &Rig, boat: &Agent<'_>, folder: &std::path::Path) {
    let branch = boat.now()["copy"]["branch"].clone();
    let closed = boat.act("/close");
    assert_eq!(closed["state"], "closed", "{closed}");
    let note = closed["note"].as_str().expect("a note");
    let patch = folder.with_extension("patch");
    assert!(note.contains(&patch.display().to_string()), "{note}");
    let patch = std::fs::read_to_string(patch).expect("the patch");
    assert!(patch.contains("unsaved.txt"), "{patch}");
    assert!(!folder.exists());
    let branch = branch.as_str().expect("a branch");
    // It had no commit of its own, so nothing of it is missing on the default branch.
    assert!(note.contains(&format!("{branch} was deleted")), "{note}");
    assert_eq!(rig.git(&rig.repository, &["branch", "--list", branch]), "");
}
