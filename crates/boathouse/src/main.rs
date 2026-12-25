//! The one binary, with the engines that it ships.

use boathouse_recipe::Recipe;
use boathouse_server::Engines;
use std::process::ExitCode;
use std::sync::Arc;

fn main() -> ExitCode {
    // This one stays first: sessions from before engines had names get its name (decision 74).
    boathouse::run(Engines::new(
        Recipe::NAME,
        Box::new(|env| Arc::new(Recipe::from_env(env))),
    ))
}
