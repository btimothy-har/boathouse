//! What ends a test's core when the test cannot. `keeper.sh` says how.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{ChildStdin, ChildStdout, Command, Stdio};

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

    /// Stops the core, removes the folders, and says whether the core stopped. The test has ended its servers.
    pub fn finish(&mut self) -> bool {
        self.tells.write_all(b"done\n").is_ok() && self.says("stopped")
    }
}
