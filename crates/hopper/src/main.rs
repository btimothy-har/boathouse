//! The one binary, with the engines that it ships.

use hopper_recipe::Recipe;
use hopper_server::Engines;
use std::process::ExitCode;
use std::sync::Arc;

fn main() -> ExitCode {
    // This one stays first: sessions from before engines had names get its name (decision 74).
    hopper::run(Engines::new(
        Recipe::NAME,
        Box::new(|env| Arc::new(Recipe::from_env(env))),
    ))
}
