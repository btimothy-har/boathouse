//! The one binary, with the engine that it ships.

use boathouse_recipe::Recipe;
use std::process::ExitCode;
use std::sync::Arc;

fn main() -> ExitCode {
    boathouse::run(Box::new(|env| Arc::new(Recipe::from_env(env))))
}
