use crate::Rig;
use serde_json::json;
use std::path::{Path, PathBuf};

fn checkouts(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).expect("the folder that was set");
    entries.map(|entry| entry.expect("one").path()).collect()
}

/// A worksite whose checkouts go where the person wants them, with only the folders they named.
pub fn own_folders(rig: &Rig) {
    for name in ["docs", "shared", "other"] {
        let folder = rig.repository.join(name);
        std::fs::create_dir(&folder).expect("a folder");
        std::fs::write(folder.join("b.txt"), "two\n").expect("a file");
    }
    rig.git(&rig.repository, &["add", "-A"]);
    rig.git(&rig.repository, &["commit", "-q", "-m", "folders"]);
    let chosen = rig.folder.join("chosen");
    let worksite = rig.repository.display().to_string();
    let set = json!({worksite: {"folder": chosen, "only": ["docs", "shared"]}});
    rig.set("copies", &set);

    let server = rig.serve();
    let agents = [
        server.open_floor(&rig.repository),
        server.open_job(&rig.repository, "avocet"),
    ];
    for agent in &agents {
        agent.reaches(&["idle", "done"]);
        agent.answers("here I am");
    }
    let made = checkouts(&chosen);
    assert_eq!(made.len(), 2, "one for each agent: {made:?}");
    for checkout in made {
        let has = |file: &str| checkout.join(file).exists();
        assert!(has("a.txt") && has("docs/b.txt") && has("shared/b.txt"));
        assert!(!has("other"), "{} has everything", checkout.display());
        assert_eq!(rig.git(&checkout, &["status", "--porcelain"]), "");
    }
    for agent in agents.iter().rev() {
        agent.act("/close");
    }
    let nothing_left = || checkouts(&chosen).is_empty().then_some(());
    crate::until("the checkouts to go", nothing_left);
    assert!(rig.repository.join("other/b.txt").exists());
}
