//! How Boathouse starts omp, reads what it wrote, and asks it one question.

mod transcript;

use boathouse_engine::wire::{KEY_VARIABLE, Reference, SERVER_VARIABLE};
use boathouse_engine::{
    Can, Command, Engine, EngineError, File, Launch, Once, Page, Position, Role,
};
use boathouse_host::run::{CommandRunner, RunOptions, SystemRunner};
use serde_json::Value;
use std::fs::OpenOptions;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const ADAPTER: &str = "omp/adapter.ts";
const SESSION: &str = "omp/session.yml";
const DOCKMASTER: &str = "omp/dockmaster.yml";
const SESSION_SETTINGS: &str = include_str!("../session.yml");
const DOCKMASTER_SETTINGS: &str = include_str!("../dockmaster.yml");
const ONCE_SETTINGS: &str = include_str!("../once.yml");

/// The version that the contract tests last passed with. Older ones may lack what the adapter needs.
const OLDEST: [u32; 3] = [19, 8, 11];
/// What a program answers when it ran out of time, as the host's runner says it.
const TIMED_OUT: i32 = 124;

/// Kept out of the way of anything that would ask a person.
const QUIET: [(&str, &str); 4] = [
    // No interactive option on the shell tool.
    ("PI_NO_PTY", "1"),
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_SSH_COMMAND", "ssh -oBatchMode=yes"),
    ("SSH_ASKPASS_REQUIRE", "never"),
];

#[derive(Debug, Clone)]
pub struct Recipe {
    program: String,
    env: Vec<(String, String)>,
}

impl Recipe {
    /// The program under its usual name, wherever the `PATH` in `env` has it. For callers that may not name it.
    pub fn from_env(env: &[(String, String)]) -> Self {
        Self::new("omp", env.to_vec())
    }

    /// `env` is the person's environment as their login shell sets it. omp runs in it when it answers one question. The
    /// host gives the same to a session.
    pub fn new(program: impl Into<String>, env: Vec<(String, String)>) -> Self {
        Self {
            program: program.into(),
            env,
        }
    }

    fn run(&self, args: &[&str], options: RunOptions<'_>) -> boathouse_host::run::CommandOutput {
        let mut env: Vec<(&str, String)> = self
            .env
            .iter()
            .map(|(name, value)| (name.as_str(), value.clone()))
            .collect();
        env.extend(QUIET.map(|(name, value)| (name, value.to_owned())));
        SystemRunner.run(
            &self.program,
            args,
            RunOptions {
                env: &env,
                ..options
            },
        )
    }
}

fn version(said: &str) -> Option<[u32; 3]> {
    let digits = said.trim().rsplit(['/', ' ', 'v']).next()?;
    let digits = digits.split('-').next()?;
    let mut parts = digits.split('.').map(|part| part.parse().ok());
    Some([parts.next()??, parts.next()??, parts.next()??])
}

fn real(folder: &Path) -> PathBuf {
    folder.canonicalize().unwrap_or_else(|_| folder.to_owned())
}

/// The folder that a conversation belongs to.
fn began_in(conversation: &Path) -> Option<PathBuf> {
    let lines = BufReader::new(std::fs::File::open(conversation).ok()?).lines();
    // It stands at the top, below a title.
    let start = lines.take(5).find_map(|line| {
        let entry: Value = serde_json::from_str(&line.ok()?).ok()?;
        (entry["type"] == "session").then_some(entry)
    })?;
    Some(real(Path::new(start["cwd"].as_str()?)))
}

/// A file that only this person can read, and that is gone when this is.
struct Private(PathBuf);

impl Private {
    fn write(what: &str, text: &str) -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("boathouse-{}-{number}-{what}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        let file_is_ours = Self(path);
        file.write_all(text.as_bytes())?;
        Ok(file_is_ours)
    }

    fn arg(&self) -> String {
        self.0.display().to_string()
    }
}

impl Drop for Private {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

impl Engine for Recipe {
    fn name(&self) -> &'static str {
        "omp"
    }

    fn can(&self) -> Can {
        Can {
            deliver_while_busy: true,
            guards: true,
            tell_subagents_apart: true,
            apply_subagents_back: true,
            structured_results: true,
        }
    }

    fn installed(&self) -> Result<String, EngineError> {
        let said = self.run(&["--version"], RunOptions::default());
        if said.code == 127 {
            return Err(EngineError::NotInstalled(
                "omp was not found. Install it, or put it on the PATH of your login shell.".into(),
            ));
        }
        let found = version(&said.stdout).filter(|_| said.code == 0);
        let Some(found) = found else {
            return Err(EngineError::NotInstalled(format!(
                "omp did not say its version (exit code {}). Run `omp --version` to see why.",
                said.code
            )));
        };
        let dotted = |v: [u32; 3]| format!("{}.{}.{}", v[0], v[1], v[2]);
        if found < OLDEST {
            return Err(EngineError::NotInstalled(format!(
                "omp {} is too old. Boathouse needs {} or newer: run `omp update`.",
                dotted(found),
                dotted(OLDEST)
            )));
        }
        Ok(dotted(found))
    }

    fn files(&self) -> Vec<File> {
        vec![
            File {
                path: ADAPTER,
                contents: include_bytes!("../../adapter/adapter.ts"),
            },
            File {
                path: SESSION,
                contents: SESSION_SETTINGS.as_bytes(),
            },
            File {
                path: DOCKMASTER,
                contents: DOCKMASTER_SETTINGS.as_bytes(),
            },
        ]
    }

    fn command(&self, launch: &Launch) -> Result<Command, EngineError> {
        let file = |path: &str| launch.files.join(path).display().to_string();
        let mut args = vec![
            "--config".to_owned(),
            file(SESSION),
            // Only the adapter: a dialog of the person's own extensions would wait for ever.
            "--no-extensions".to_owned(),
            "--extension".to_owned(),
            file(ADAPTER),
            // A title costs a request, and nobody sees it.
            "--no-title".to_owned(),
            // It would move to a temporary folder when the place is the person's home.
            "--allow-home".to_owned(),
        ];
        // The last one wins.
        match launch.role {
            Role::Dockmaster => args.extend(["--config".to_owned(), file(DOCKMASTER)]),
            Role::Skipper => {}
        }
        if let Some(conversation) = &launch.resume {
            // By the file and never by its id: omp asks a question when the id's folder is gone.
            if !Path::new(&conversation.0).is_file() {
                return Err(EngineError::NoConversation);
            }
            // omp works where a conversation began, whatever folder it is started in. A fork begins here.
            let goes_on = match began_in(Path::new(&conversation.0)) {
                Some(folder) if folder == real(&launch.cwd) => "--resume",
                _ => "--fork",
            };
            args.extend([goes_on.to_owned(), conversation.0.clone()]);
        }
        let mut env = QUIET
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .to_vec();
        env.push((SERVER_VARIABLE.to_owned(), launch.server.clone()));
        env.push((KEY_VARIABLE.to_owned(), launch.key.reveal().to_owned()));
        Ok(Command {
            program: self.program.clone(),
            args,
            env,
        })
    }

    fn transcript(&self, conversation: &Reference, from: Position) -> Result<Page, EngineError> {
        transcript::read(Path::new(&conversation.0), from)
    }

    fn run_once(&self, once: &Once) -> Result<Value, EngineError> {
        let failed = |error: io::Error| {
            EngineError::Failed(format!("the question could not be written down: {error}"))
        };
        // Through files, since a prompt may be long and one that starts with `@` or `-` would mean something else.
        let prompt = Private::write("prompt.md", &once.prompt).map_err(failed)?;
        let schema = Private::write("schema.json", &once.schema.to_string()).map_err(failed)?;
        let session = Private::write("session.yml", SESSION_SETTINGS).map_err(failed)?;
        let settings = Private::write("once.yml", ONCE_SETTINGS).map_err(failed)?;
        let said = self.run(
            &[
                "--print",
                "--config",
                &session.arg(),
                "--config",
                &settings.arg(),
                "--no-extensions",
                "--no-session",
                "--no-title",
                "--allow-home",
                "--output-schema",
                &schema.arg(),
            ],
            RunOptions {
                cwd: Some(&once.cwd),
                timeout: Some(once.limit),
                stdin_file: Some(&prompt.0),
                ends_with_us: true,
                ..RunOptions::default()
            },
        );
        match said.code {
            0 => serde_json::from_str(said.stdout.trim()).map_err(|_| {
                EngineError::Failed("omp answered with something that is not JSON".into())
            }),
            TIMED_OUT => Err(EngineError::TimedOut),
            4 => Err(EngineError::Failed(
                "omp gave no answer that fits the schema".into(),
            )),
            code => Err(EngineError::Failed(format!(
                "omp ended with exit code {code}"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_read_and_compared_as_numbers() {
        assert_eq!(version("omp/19.8.11\n"), Some([19, 8, 11]));
        assert_eq!(version("omp v19.10.0-canary.1"), Some([19, 10, 0]));
        assert_eq!(version("command not found"), None);
        assert!(version("omp/19.10.0") > Some(OLDEST));
    }

    /// A server that starts at login has a `PATH` of its own, which has next to nothing on it.
    #[test]
    fn the_program_is_found_on_the_path_of_the_persons_shell() {
        let folder = std::env::temp_dir().join(format!("boathouse-path-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("omp");
        // Written by another process: Linux runs no file that is open for writing, and a program that another test starts
        // at that moment would hold it open.
        let script = "printf '#!/bin/sh\\necho omp/99.1.2\\n' >\"$0\" && chmod 755 \"$0\"";
        let written = std::process::Command::new("/bin/sh")
            .args(["-c", script])
            .arg(&program)
            .status();
        assert!(written.unwrap().success());
        let env = |path: &Path| [("PATH".to_owned(), path.display().to_string())];
        let found = Recipe::from_env(&env(&folder)).installed();
        let missing = Recipe::from_env(&env(&folder.join("none"))).installed();
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(found.unwrap().contains("99.1.2"));
        assert!(matches!(missing, Err(EngineError::NotInstalled(_))));
    }

    #[test]
    fn a_missing_program_says_what_to_do() {
        let missing = Recipe::new("/nowhere/omp", Vec::new()).installed();
        assert!(
            matches!(missing, Err(EngineError::NotInstalled(why)) if why.contains("Install it"))
        );
    }
}
