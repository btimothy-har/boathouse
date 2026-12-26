//! The environment of a test's programs, and the one way to start them.
//!
//! Hopper, the core and the system's service manager all fall back to what the person has when a variable is missing,
//! and follow whatever they inherit. So they inherit nothing here, and everything that says where they look is worked out
//! from the test's own folder. What leads out of it is refused before a program starts. `make layout` sees to it that
//! no test starts one in another way.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

/// All that a test's programs have from the person who runs it. Linux adds `XDG_RUNTIME_DIR`, through which systemd is
/// reached.
const INHERITED: [&str; 1] = ["PATH"];
/// What the server listens on when nobody says a port, and so what the person's own one does.
const USUAL_PORT: u64 = 7430;

#[derive(Debug, Clone)]
pub struct Apart {
    /// The test's own. The first is where its programs work.
    folders: Vec<PathBuf>,
    vars: BTreeMap<String, String>,
}

impl Apart {
    /// Makes the folders that belong to it below `folder`, which should have a short path that no other test has: a
    /// socket's may have 103 bytes on macOS. `home` is where Hopper keeps its files. `env` is laid over the rest, and
    /// may lead into `folder` or one of `more`.
    ///
    /// Panics when `env` leads anywhere else.
    pub fn new(folder: &Path, home: &Path, more: &[&Path], env: &[(String, String)]) -> Self {
        std::fs::create_dir_all(home).expect("a folder");
        let mut vars = BTreeMap::new();
        for name in INHERITED {
            vars.extend(std::env::var(name).map(|value| (name.to_owned(), value)));
        }
        for (name, sub) in [
            ("HOME", "h"),
            ("TMPDIR", "t"),
            ("XDG_STATE_HOME", "s"),
            ("XDG_CONFIG_HOME", "c"),
            ("XDG_DATA_HOME", "d"),
            ("XDG_CACHE_HOME", "e"),
            ("XDG_RUNTIME_DIR", "r"),
        ] {
            let sub = folder.join(sub);
            std::fs::create_dir_all(&sub).expect("a folder");
            vars.insert(name.to_owned(), sub.display().to_string());
        }
        vars.insert("SHELL".to_owned(), "/bin/sh".to_owned());
        vars.insert("HOPPER_HOME".to_owned(), home.display().to_string());
        vars.insert("HC_SESSION".to_owned(), "t".to_owned());
        vars.extend(env.iter().cloned());
        // An engine's folder for temporary files is not where a test's agents may write.
        let temporary = folder.join("t").display().to_string();
        vars.insert("TMPDIR".to_owned(), temporary);
        let mut folders = vec![folder.to_owned(), home.to_owned()];
        folders.extend(more.iter().map(|&one| one.to_owned()));
        let apart = Self { folders, vars }.checked();
        for (name, place) in &apart.vars {
            if name == "HOME" || (name.starts_with("XDG_") && name.ends_with("_HOME")) {
                std::fs::create_dir_all(place).expect("a folder");
            }
        }
        apart
    }

    /// For a test that needs the login service. On Linux that is reached in the person's own folder for sockets, where
    /// only its name keeps a core apart from theirs.
    pub fn with_services(self) -> Self {
        let runtime = std::env::var("XDG_RUNTIME_DIR").ok();
        match runtime.filter(|_| cfg!(target_os = "linux")) {
            Some(runtime) => {
                let session = name(&self.folders[0]);
                self.with(&[("XDG_RUNTIME_DIR", &runtime), ("HC_SESSION", &session)])
            }
            None => self,
        }
    }

    /// The same with these variables. Panics when one of them leads out of the test's folders.
    pub fn with(mut self, vars: &[(&str, &str)]) -> Self {
        let owned = |(name, value): &(&str, &str)| ((*name).to_owned(), (*value).to_owned());
        self.vars.extend(vars.iter().map(owned));
        self.checked()
    }

    fn checked(self) -> Self {
        if let Err(why) = check(&self.vars, &self.folders) {
            panic!("{why}");
        }
        self
    }

    pub fn vars(&self) -> &BTreeMap<String, String> {
        &self.vars
    }

    /// Any program but Hopper. It works in the test's folder.
    pub fn command(&self, program: impl AsRef<OsStr>) -> Command {
        let mut command = Command::new(program);
        command
            .env_clear()
            .envs(&self.vars)
            .current_dir(&self.folders[0]);
        command
    }

    /// Hopper itself. Panics when its settings name no port, since a server would then take the person's.
    pub fn hopper(&self, program: impl AsRef<OsStr>) -> Command {
        if let Err(why) = check_port(Path::new(&self.vars["HOPPER_HOME"])) {
            panic!("{why}");
        }
        self.command(program)
    }
}

/// Whether the core's program is there. It is asked in an empty environment, and starts nothing.
pub fn has_core_program() -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut asked = Command::new("herdr-core");
    asked.arg("--version").env_clear().env("PATH", path);
    asked.env("HOME", "/nonexistent");
    asked.output().is_ok_and(|out| out.status.success())
}

fn name(folder: &Path) -> String {
    let name = folder.file_name().expect("a name");
    name.to_string_lossy().into_owned()
}

/// Where this really is, also when the last part of it is not there yet.
fn real(path: &Path) -> Option<PathBuf> {
    if !path.is_absolute() || path.components().any(|part| part == Component::ParentDir) {
        return None;
    }
    path.ancestors().find_map(|above| {
        let rest = path.strip_prefix(above).ok()?;
        Some(above.canonicalize().ok()?.join(rest))
    })
}

/// Whether programs with these variables stay in these folders. The error says what to do.
pub fn check(vars: &BTreeMap<String, String>, folders: &[PathBuf]) -> Result<(), String> {
    const HOW: &str = "Take the environment from `Apart` in crates/host/rig/src/apart.rs, and lay only \
         folders of the test's own over it";
    let refuse = |what: String| {
        Err(format!(
            "this test could reach what is the person's: {what}. {HOW}"
        ))
    };
    let get = |name: &str| vars.get(name).filter(|value| !value.is_empty());
    let folders: Vec<_> = folders.iter().filter_map(|folder| real(folder)).collect();
    let is_own = |path: &str| {
        real(Path::new(path)).is_some_and(|path| folders.iter().any(|own| path.starts_with(own)))
    };
    for name in [
        "HOPPER_HOME",
        "HOME",
        "XDG_STATE_HOME",
        "XDG_RUNTIME_DIR",
        "HC_SESSION",
        "SHELL",
    ] {
        if get(name).is_none() {
            return refuse(format!("{name} is missing"));
        }
    }
    let session = &vars["HC_SESSION"];
    if session == "default" || session.contains('/') {
        return refuse("HC_SESSION is not a name of the test's own".to_owned());
    }
    // Only there for systemd, and then the core's name has to do what the folder does otherwise.
    let has_own_name = folders
        .first()
        .is_some_and(|own| session.starts_with(&name(own)));
    let may_share = cfg!(target_os = "linux") && has_own_name;
    for (name, value) in vars {
        let is_place = name == "HOME"
            || name == "HOPPER_HOME"
            || name == "HC_SOCKET"
            || (name.starts_with("XDG_") && name.ends_with("_HOME"))
            || (name == "XDG_RUNTIME_DIR" && !may_share);
        if is_place && !is_own(value) {
            return refuse(format!("{name} is outside of the test's folders"));
        }
        if name.starts_with("HC_") && !["HC_SESSION", "HC_SOCKET"].contains(&name.as_str()) {
            return refuse(format!("{name} is about a terminal that is not the test's"));
        }
    }
    Ok(())
}

/// Settings that cannot be read are fine: the server says so and does not start.
pub fn check_port(home: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(home.join("config/settings.json"));
    let settings = text.map(|text| serde_json::from_str::<serde_json::Value>(&text));
    let port = match &settings {
        Ok(Ok(settings)) => settings["port"].as_u64(),
        Ok(Err(_)) => return Ok(()),
        Err(_) => None,
    };
    match port {
        Some(port) if port != USUAL_PORT => Ok(()),
        _ => Err(format!(
            "this test's server could take port {USUAL_PORT}, which is the person's: write another \"port\" into \
             config/settings.json in its HOPPER_HOME first, or 0 for any"
        )),
    }
}
