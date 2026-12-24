//! The fake engine as a program that this crate's tests can start. Cargo builds examples along with the tests.

use std::process::ExitCode;

fn main() -> ExitCode {
    boathouse_fake_engine::run()
}
