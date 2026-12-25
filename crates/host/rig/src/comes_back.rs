use crate::{Rig, until};

const READY: &[&str] = &["idle", "done"];

/// The machine restarts, and later the core stops while the server runs. Nobody starts a core by hand, and the agent
/// goes on in the same conversation both times.
pub fn comes_back(rig: &Rig) {
    // The first agent needs a core, and there is none.
    rig.core("stop");
    let server = rig.serve();
    let id = {
        let dock = server.open_dock(&rig.repository);
        dock.reaches(READY);
        dock.answers("before");
        dock.id
    };

    server.kill();
    rig.core("stop");
    let server = rig.serve();
    let dock = server.agent(&id);
    dock.answers("after the machine came back");

    let first = rig.core("status");
    rig.core("stop");
    until("another core", || {
        // `server status` would start one itself, so the agent is asked.
        let screen = server.ask("GET", &dock.path("/screen"), None);
        (screen.status == 200).then_some(())
    });
    dock.answers("after the core came back");
    assert_ne!(rig.core("status")["pid"], first["pid"]);
    for words in ["before", "after the machine came back"] {
        dock.said_once(words);
    }
}
