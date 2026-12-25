use hopper_engine::{Models, Role};
use hopper_fake_engine::Fake;
use hopper_fake_engine::contract::Rig;
use std::fs;
use std::time::Duration;

struct Folder(std::path::PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fake(test: &str) -> Option<Rig> {
    let folder = std::env::temp_dir().join(format!("hopper-fake-{}-{test}", std::process::id()));
    fs::create_dir_all(folder.join("work")).expect("a folder");
    let folder = folder.canonicalize().expect("a real path");
    let program = env!("CARGO_BIN_EXE_hopper-fake-engine");
    Some(Rig {
        engine: Box::new(Fake::new(program, &folder)),
        role: Role::Foreman,
        models: Models::default(),
        env: Vec::new(),
        patience: Duration::from_secs(10),
        keep: Box::new(Folder(folder.clone())),
        folder,
    })
}

hopper_fake_engine::contract_tests!(fake);
