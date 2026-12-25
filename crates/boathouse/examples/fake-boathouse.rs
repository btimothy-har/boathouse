//! The whole binary with the fake engine in it, for tests that let the server start agents. An example never ships.
//!
//! It has the engine that Boathouse ships too, under its own name and with the fake as the second one. Which of the two
//! comes first is in `BOATHOUSE_FIRST`: nothing for the fake, and anything for the other.

use boathouse_fake_engine::Fake;
use boathouse_recipe::Recipe;
use boathouse_server::{Engines, MakeEngine};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

fn main() -> ExitCode {
    let fake: MakeEngine = Box::new(|_| {
        // Cargo puts the examples side by side.
        let engine = std::env::current_exe().map(|own| own.with_file_name("fake-engine"));
        let home = std::env::var_os("BOATHOUSE_HOME").unwrap_or_default();
        let talks = PathBuf::from(home).join("talks");
        Arc::new(Fake::new(engine.unwrap_or_default(), talks))
    });
    let real: MakeEngine = Box::new(|env| Arc::new(Recipe::from_env(env)));
    boathouse::run(if std::env::var_os("BOATHOUSE_FIRST").is_none() {
        Engines::new("fake", fake).and(Recipe::NAME, real)
    } else {
        Engines::new(Recipe::NAME, real).and("fake", fake)
    })
}
