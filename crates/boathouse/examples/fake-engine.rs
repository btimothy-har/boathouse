//! The fake engine as a program that this crate's tests build and start. An example never ships.

use std::process::ExitCode;

fn main() -> ExitCode {
    boathouse_fake_engine::run()
}
