//! The environment that the person's own shell sets up.
//!
//! A server that starts at login knows little more than `HOME`. The tools an agent needs are on the `PATH` that the
//! person's shell files build, so the shell is run once to ask for it. Agents then start without a shell, and nothing in
//! those files can hold one up.

use crate::run::{CommandRunner, RunOptions};
use boathouse_domain::printable_line;
use std::time::Duration;

/// Slow shell files take a second or two. One that waits for an answer never ends.
const LIMIT: Duration = Duration::from_secs(20);

/// Shell files may print whatever they like, so the environment is what stands between two of these.
const MARK: &str = "---boathouse-environment---";

/// Asks `shell`, which is the person's `SHELL`, as a login shell and an interactive one: people set their `PATH` in the
/// files of either.
///
/// The error says why there is no answer, in words for the person.
pub fn environment(
    runner: &dyn CommandRunner,
    shell: &str,
) -> Result<Vec<(String, String)>, String> {
    environment_within(runner, shell, LIMIT)
}

fn environment_within(
    runner: &dyn CommandRunner,
    shell: &str,
    limit: Duration,
) -> Result<Vec<(String, String)>, String> {
    // Every shell in use reads this alike, fish included.
    let script = format!("echo; echo {MARK}; /usr/bin/env -0; echo {MARK}");
    let options = RunOptions {
        timeout: Some(limit),
        ..Default::default()
    };
    let out = runner.run(shell, &["-l", "-i", "-c", &script], options);
    let mut parts = out.stdout.split(MARK);
    // The last command of a shell's files decides nothing here, so neither does the exit code.
    let (Some(_), Some(found), Some(_)) = (parts.next(), parts.next(), parts.next()) else {
        let said = out
            .stderr
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty());
        let said: String = printable_line(said.unwrap_or("it said nothing"))
            .chars()
            .take(200)
            .collect();
        return Err(format!(
            "{} did not tell its environment (exit {}): {said}. Check that `{} -l -i -c true` ends by itself",
            printable_line(shell),
            out.code,
            printable_line(shell)
        ));
    };
    Ok(found
        .trim_start_matches(['\r', '\n'])
        .split('\0')
        .filter_map(|entry| entry.split_once('='))
        .filter(|(name, _)| belongs_to_the_person(name))
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect())
}

/// Whether a variable is the person's, and not about the shell that was asked, a terminal, or Boathouse itself.
fn belongs_to_the_person(name: &str) -> bool {
    let of_the_shell = ["_", "PWD", "OLDPWD", "SHLVL", "GIT_TERMINAL_PROMPT"];
    let of_a_terminal = ["TERM", "COLORTERM", "LINES", "COLUMNS"];
    !name.is_empty()
        && !of_the_shell.contains(&name)
        && !of_a_terminal.contains(&name)
        && !name.starts_with("TERM_")
        && !name.starts_with("HC_")
        && !name.starts_with("BOATHOUSE_")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::SystemRunner;
    use crate::test_folder::Folder;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    /// A shell that reads `files` first, as a real one reads the person's.
    fn shell(folder: &Folder, files: &str) -> String {
        let path = folder.0.join("shell");
        let text = format!("#!/bin/sh\n{files}\nshift 3\neval \"$1\"\n");
        fs::write(&path, text).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path.to_str().unwrap().to_owned()
    }

    fn get<'a>(env: &'a [(String, String)], name: &str) -> Option<&'a str> {
        let found = env.iter().find(|(key, _)| key == name);
        found.map(|(_, value)| value.as_str())
    }

    #[test]
    fn what_the_shell_files_set_is_found_whatever_they_print() {
        let folder = Folder::new("shell");
        let files = "echo Welcome=back; printf 'no newline'; export TOOLS=/opt/tools\n\
                     export LINES_OF='one\ntwo=2'; export BOATHOUSE_KEY=k TERM=dumb HC_PANE=1";
        let env = environment(&SystemRunner, &shell(&folder, files)).unwrap();
        assert_eq!(get(&env, "TOOLS"), Some("/opt/tools"));
        assert_eq!(get(&env, "LINES_OF"), Some("one\ntwo=2"));
        assert!(get(&env, "PATH").is_some());
        for name in ["Welcome", "BOATHOUSE_KEY", "TERM", "HC_PANE", "PWD", "_"] {
            assert_eq!(get(&env, name), None, "{name}");
        }
    }

    #[test]
    fn a_shell_that_waits_or_fails_is_named() {
        let folder = Folder::new("shell-bad");
        let limit = Duration::from_millis(300);
        let waits = environment_within(&SystemRunner, &shell(&folder, "sleep 30"), limit);
        assert!(waits.unwrap_err().contains("timed out after 300 ms"));
        let fails = shell(&folder, "echo broken >&2; exit 4");
        let error = environment(&SystemRunner, &fails).unwrap_err();
        assert!(error.contains("(exit 4): broken"), "{error}");
        let missing = environment(&SystemRunner, "/no/such/shell").unwrap_err();
        assert!(missing.contains("(exit 127)"), "{missing}");
    }

    #[test]
    fn the_shells_on_this_machine_answer() {
        for shell in ["/bin/sh", "/bin/bash", "/bin/zsh", "/usr/bin/fish"] {
            if fs::exists(shell).unwrap() {
                let env = environment(&SystemRunner, shell).unwrap();
                assert!(get(&env, "PATH").is_some(), "{shell}");
            }
        }
    }
}
