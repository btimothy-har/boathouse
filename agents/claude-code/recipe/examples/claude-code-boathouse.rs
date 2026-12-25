//! The whole binary with Claude Code as its only engine, for the tests. An example never ships.

use boathouse_claude_code::Recipe;
use boathouse_server::Engines;
use std::process::ExitCode;
use std::sync::Arc;

fn main() -> ExitCode {
    boathouse::run(Engines::new(
        Recipe::NAME,
        Box::new(|env| Arc::new(Recipe::from_env(env))),
    ))
}
