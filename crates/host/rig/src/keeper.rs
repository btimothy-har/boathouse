//! What ends a test's core when the test cannot. `keeper.sh` says how.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{ChildStdin, ChildStdout, Command, Output, Stdio};

pub struct Keeper {
    tells: ChildStdin,
    says: BufReader<ChildStdout>,
}

impl Keeper {
    /// Starts the core that `env` is about. The first of the folders is where it works, and all of them go at the end.
    pub fn start(env: &BTreeMap<String, String>, folders: &[&Path]) -> Self {
        let mut script = Command::new("/bin/sh")
            .args(["-c", include_str!("../keeper.sh"), "keeper", "herdr-core"])
            .args(folders)
            .env_clear()
            .envs(env)
            .current_dir(folders[0])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .process_group(0)
            .spawn()
            .expect("start the keeper");
        let mut keeper = Self {
            tells: script.stdin.take().expect("its input"),
            says: BufReader::new(script.stdout.take().expect("its output")),
        };
        // It goes on in the background.
        assert!(script.wait().expect("wait").success());
        assert!(keeper.says("ready"), "the core did not start");
        keeper
    }

    fn says(&mut self, word: &str) -> bool {
        let mut line = String::new();
        self.says.read_line(&mut line).is_ok() && line.trim_end() == word
    }

    /// Has it end this server too.
    #[allow(dead_code, reason = "not every test with a core has a server")]
    pub fn minds(&self, server: u32) {
        writeln!(&self.tells, "server {server}").expect("tell the keeper");
    }

    /// Runs a command of Hopper to its end. It starts only once the keeper knows of it, which then waits for it.
    #[allow(dead_code, reason = "not every test with a core runs one")]
    pub fn runs(&self, command: &Command) -> Output {
        let mut waits = Command::new("/bin/sh");
        waits
            .args(["-c", "read -r _ && exec \"$0\" \"$@\" </dev/null"])
            .arg(command.get_program())
            .args(command.get_args())
            .env_clear()
            .envs(command.get_envs().filter_map(|(k, v)| Some((k, v?))));
        if let Some(folder) = command.get_current_dir() {
            waits.current_dir(folder);
        }
        waits.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = waits.stderr(Stdio::piped()).spawn().expect("run hopper");
        writeln!(&self.tells, "program {}", child.id()).expect("tell the keeper");
        let mut go = child.stdin.take().expect("its input");
        go.write_all(b"go\n").expect("start it");
        let out = child.wait_with_output().expect("wait for hopper");
        writeln!(&self.tells, "program").expect("tell the keeper");
        out
    }

    /// Stops the core, removes the folders, and says whether the core stopped. The test has ended its servers.
    pub fn finish(&mut self) -> bool {
        self.tells.write_all(b"done\n").is_ok() && self.says("stopped")
    }
}
