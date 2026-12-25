use boathouse_engine::Role;
use boathouse_fake_engine::Fake;
use boathouse_fake_engine::contract::Rig;
use std::fs;
use std::time::Duration;

struct Folder(std::path::PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fake(test: &str) -> Option<Rig> {
    let folder = std::env::temp_dir().join(format!("boathouse-fake-{}-{test}", std::process::id()));
    fs::create_dir_all(folder.join("work")).expect("a folder");
    let folder = folder.canonicalize().expect("a real path");
    let program = env!("CARGO_BIN_EXE_boathouse-fake-engine");
    Some(Rig {
        engine: Box::new(Fake::new(program, &folder)),
        role: Role::Dockmaster,
        env: Vec::new(),
        patience: Duration::from_secs(10),
        keep: Box::new(Folder(folder.clone())),
        folder,
    })
}

boathouse_fake_engine::contract_tests!(fake);
