//! The one binary, with the engines that it ships.

use boathouse_recipe::Recipe;
use boathouse_server::Engines;
use std::process::ExitCode;
use std::sync::Arc;

fn main() -> ExitCode {
    boathouse::run(Engines::new(
        Recipe::NAME,
        Box::new(|env| Arc::new(Recipe::from_env(env))),
    ))
}
