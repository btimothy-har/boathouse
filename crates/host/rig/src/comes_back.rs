use crate::{Rig, until};

const READY: &[&str] = &["idle", "done"];

/// The machine restarts, and later the core stops while the server runs. Nobody starts a core by hand, and the agent
/// goes on in the same conversation both times.
pub fn comes_back(rig: &Rig) {
    // The first agent needs a core, and there is none.
    rig.core("stop");
    let server = rig.serve();
    let id = {
        let floor = server.open_floor(&rig.repository);
        floor.reaches(READY);
        floor.answers("before");
        floor.id
    };

    server.kill();
    rig.core("stop");
    let server = rig.serve();
    let floor = server.agent(&id);
    floor.answers("after the machine came back");

    let first = rig.core("status");
    rig.core("stop");
    until("another core", || {
        // `server status` would start one itself, so the agent is asked.
        let screen = server.ask("GET", &floor.path("/screen"), None);
        (screen.status == 200).then_some(())
    });
    floor.answers("after the core came back");
    assert_ne!(rig.core("status")["pid"], first["pid"]);
    for words in ["before", "after the machine came back"] {
        floor.said_once(words);
    }
}
