//! Starts the core when none runs. It never stops one and never restarts one, because a person's own terminals are in the
//! same core.

use super::{TerminalError, Terminals};
use crate::run::{CommandRunner, RunOptions};
use boathouse_domain::printable_line;
use serde_json::Value;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

/// What decides where a core listens. The one that is started has to listen where this server looks for it, so these
/// stay as this server has them, set or not.
const WHERE: [&str; 5] = [
    "HC_SOCKET",
    "HC_SESSION",
    "XDG_RUNTIME_DIR",
    "XDG_STATE_HOME",
    "HOME",
];
/// The program that starts what holds the terminals, looked for on the person's `PATH`.
pub const CORE_PROGRAM: &str = "herdr-core";
const LOOK_AGAIN: Duration = Duration::from_millis(50);

impl Terminals {
    /// Makes sure that a core runs. `env` gives the environment that the person's login shell sets up: every terminal the
    /// person opens in the core later builds on it.
    ///
    /// Two of these can come together, also from two programs: the core's own start leaves one that runs alone. The
    /// error is in words for the person.
    pub fn wake(
        &self,
        runner: &dyn CommandRunner,
        env: impl FnOnce() -> Result<Vec<(String, String)>, String>,
    ) -> Result<(), String> {
        // A core that is being restarted or upgraded is away for a moment, and whoever does that brings it back.
        match self.await_core() {
            Err(TerminalError::NoCore) => {}
            other => return other.map_err(|e| e.to_string()),
        }
        let started = start(runner, &env()?);
        // Whatever the command said, a core that answers is all that is wanted.
        match (self.await_core(), started) {
            (Ok(()), _) => Ok(()),
            (Err(TerminalError::NoCore), Err(why)) => Err(format!(
                "Herdr's core does not run and did not start: {why}"
            )),
            (Err(why), _) => Err(why.to_string()),
        }
    }

    /// Waits a moment for a core to be there.
    fn await_core(&self) -> Result<(), TerminalError> {
        let end = Instant::now() + self.limits.away;
        loop {
            match self.connect() {
                Err(TerminalError::NoCore) if Instant::now() < end => thread::sleep(LOOK_AGAIN),
                other => return other.map(drop),
            }
        }
    }
}

/// Whether a core could be started with this environment. Starts nothing.
pub fn can_start_core(runner: &dyn CommandRunner, env: &[(String, String)]) -> Result<(), String> {
    run(runner, env, &["--version"])
}

fn start(runner: &dyn CommandRunner, env: &[(String, String)]) -> Result<(), String> {
    run(runner, env, &["server", "start"])
}

fn run(runner: &dyn CommandRunner, env: &[(String, String)], args: &[&str]) -> Result<(), String> {
    let is_theirs = |name: &str| !WHERE.contains(&name);
    let given: Vec<(&str, String)> = env
        .iter()
        .filter(|(name, _)| is_theirs(name))
        .map(|(name, value)| (name.as_str(), value.clone()))
        .collect();
    // What is about this server, or about a terminal that it was started from, is nothing for the person's terminals.
    let own: Vec<String> = std::env::vars_os()
        .filter_map(|(name, _)| name.into_string().ok())
        .filter(|name| is_theirs(name))
        .filter(|name| name.starts_with("BOATHOUSE_") || name.starts_with("HC_"))
        .collect();
    let options = RunOptions {
        cwd: Some(Path::new("/")),
        env: &given,
        env_remove: &own.iter().map(String::as_str).collect::<Vec<_>>(),
        ..Default::default()
    };
    // The runner forbids git to ask for passwords. In the person's own terminals it may.
    let all = [&["-u", "GIT_TERMINAL_PROMPT", CORE_PROGRAM], args].concat();
    let out = runner.run("/usr/bin/env", &all, options);
    match out.code {
        0 => Ok(()),
        127 => Err(
            "there is no `herdr-core` on the PATH that your login shell sets up. Install Herdr's core"
                .to_owned(),
        ),
        code => Err(format!(
            "`herdr-core {}` failed (exit {code}): {}",
            args.join(" "),
            why(&out.stdout, &out.stderr)
        )),
    }
}

/// What a failed command said, on one line.
fn why(stdout: &str, stderr: &str) -> String {
    let said = |text: &str| {
        let line = text.lines().rev().find(|line| !line.trim().is_empty())?;
        let error = serde_json::from_str::<Value>(line).ok();
        let message = error.and_then(|e| Some(e["error"]["message"].as_str()?.to_owned()));
        Some(message.unwrap_or_else(|| line.trim().to_owned()))
    };
    let said = said(stderr).or_else(|| said(stdout));
    printable_line(&said.unwrap_or_else(|| "it said nothing".to_owned()))
        .chars()
        .take(200)
        .collect()
}
