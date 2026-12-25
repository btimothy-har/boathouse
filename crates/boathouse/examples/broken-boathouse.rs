//! A Boathouse that cannot be installed, in the way that `BOATHOUSE_BROKEN` says. For the tests of an upgrade.

use boathouse_recipe::Recipe;
use boathouse_server::Engines;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

/// Fails after it has already damaged the store.
fn upgrade_store(path: &Path) -> Result<(), String> {
    if std::env::var("BOATHOUSE_BROKEN").is_ok_and(|how| how == "store") {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .open(path)
            .expect("open");
        file.write_all(b"this is no store").expect("write");
        return Err("the store could not be brought up to date".to_owned());
    }
    boathouse::upgrade_store(path)
}

fn main() -> ExitCode {
    if std::env::args()
        .nth(1)
        .is_some_and(|first| first == "serve")
    {
        eprintln!("this one never serves");
        return ExitCode::FAILURE;
    }
    boathouse::run_with(
        Engines::new(
            Recipe::NAME,
            Box::new(|env| Arc::new(Recipe::from_env(env))),
        ),
        upgrade_store,
    )
}
