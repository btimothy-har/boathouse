//! A folder for one test, gone when the test is.

use crate::{Random, SystemRandom};
use std::path::PathBuf;

pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(tag: &str) -> Self {
        let name = format!("boathouse-{tag}-{:016x}", SystemRandom.bits());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&path).unwrap();
        Self(path.canonicalize().unwrap())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
