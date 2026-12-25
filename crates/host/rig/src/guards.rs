use crate::Rig;
use crate::server::Agent;
use boathouse_fake_engine::{Script, Step};
use std::path::PathBuf;

/// A Dockmaster changes nothing in the person's folder or its own checkout, and a Skipper only its own copy. Both may
/// use temporary folders.
pub fn guards(rig: &Rig) {
    let server = rig.serve();
    let dock = server.open_dock(&rig.repository);
    let boat = server.open_boat(&rig.repository, "avocet");
    for agent in [&dock, &boat] {
        agent.reaches(&["idle", "done"]);
    }
    let copy = boat.folder();
    let temporary = rig.folder.join("t");
    let own = rig.dock_folder().expect("a checkout");
    let writes = |agent: &Agent<'_>, path: PathBuf| {
        let post = agent.tell(&Script::then_say([Step::Write(path.clone())], "went on"));
        agent.progress(post, "answered");
        path.exists()
    };
    assert!(!writes(&dock, rig.repository.join("by-the-dock.txt")));
    assert!(!writes(&dock, own.join("by-the-dock.txt")));
    assert!(!writes(&dock, copy.join("by-the-dock.txt")));
    assert!(writes(&dock, temporary.join("by-the-dock.txt")));
    assert!(!writes(&boat, rig.repository.join("by-the-boat.txt")));
    assert!(writes(&boat, copy.join("by-the-boat.txt")));
    assert!(writes(&boat, temporary.join("by-the-boat.txt")));
}
