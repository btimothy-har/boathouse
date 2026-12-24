//! The whole binary with the fake engine in it, for tests that let the server start agents. An example never ships.

use boathouse_fake_engine::Fake;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

fn main() -> ExitCode {
    boathouse::run(Box::new(|_| {
        // Cargo puts the examples side by side.
        let engine = std::env::current_exe().map(|own| own.with_file_name("fake-engine"));
        let home = std::env::var_os("BOATHOUSE_HOME").unwrap_or_default();
        let talks = PathBuf::from(home).join("talks");
        Arc::new(Fake::new(engine.unwrap_or_default(), talks))
    }))
}
