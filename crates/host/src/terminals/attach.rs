//! Puts a person's own terminal on a session. That works in any terminal, and needs the core's program and no app.

use super::{CORE_PROGRAM, TerminalError, Terminals};
use boathouse_domain::SessionId;
use std::io::ErrorKind;
use std::process::Command;

/// Why a person's terminal is no longer on a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    /// They left, with Ctrl+\. The session goes on.
    Left,
    /// The session's terminal ended.
    Ended,
}

impl Terminals {
    /// Puts the terminal that this process runs in on a session, until the person leaves or the session ends. What went
    /// wrong in between is on the screen already.
    pub fn attach(&self, session: &SessionId) -> Result<After, TerminalError> {
        let address = self.live(&mut self.connect()?, session)?;
        let done = Command::new(CORE_PROGRAM)
            .args(["attach", &address])
            // The one this session is in, whichever core this terminal itself belongs to.
            .env("HC_SOCKET", &self.socket)
            .status()
            .map_err(|error| match error.kind() {
                ErrorKind::NotFound => TerminalError::NoProgram,
                _ => TerminalError::Refused(error.to_string()),
            })?;
        let still_there = self
            .connect()
            .and_then(|mut line| self.live(&mut line, session))
            .is_ok();
        match (still_there, done.success()) {
            (true, true) => Ok(After::Left),
            (true, false) => Err(TerminalError::Refused(
                "`herdr-core attach` failed".to_owned(),
            )),
            (false, _) => Ok(After::Ended),
        }
    }
}
