//! An engine that follows a script, and the tests that every engine has to pass.
//!
//! The fake speaks to the server exactly as a real adapter does, runs in a terminal and reports its state there, so the
//! server can be tested end to end on a machine without any engine. [`contract`] holds the tests: an engine's own crate
//! runs them with [`contract_tests!`].

pub mod contract;
mod engine;
pub mod http;
mod program;
pub mod real;
mod script;
pub mod stand_in;
pub mod terminal;

/// A small image that is all red.
pub const RED: &[u8] = include_bytes!("../red.png");

pub use engine::Fake;
pub use program::run;
pub use script::{Script, Step};
pub use terminal::Terminal;
