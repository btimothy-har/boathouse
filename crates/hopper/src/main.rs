//! The one binary, with the engines that it ships.

use hopper_server::Engines;
use std::process::ExitCode;
use std::sync::Arc;
use {hopper_recipe as first, hopper_second_recipe as second};

fn main() -> ExitCode {
    // The first one stays first: it does what nobody set, and sessions from before engines had
    // names get its name (decision 74).
    let engines = Engines::new(
        first::Recipe::NAME,
        Box::new(|env| Arc::new(first::Recipe::from_env(env))),
    )
    .and(
        second::Recipe::NAME,
        Box::new(|env| Arc::new(second::Recipe::from_env(env))),
    );
    hopper::run(engines)
}
