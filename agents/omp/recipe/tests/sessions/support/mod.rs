//! Sets real omp up for one test: a home of its own, and a stand-in for its model.

pub mod model;

use hopper_engine::{Engine, Models, Role};
use hopper_fake_engine::contract::Rig;
use hopper_recipe::Recipe;
use model::Model;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Where omp is, or `None` on a machine without it. `HOPPER_REQUIRE_OMP=1` turns that into a failure.
pub fn program() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let found = std::env::split_paths(&path)
        .map(|dir| dir.join("omp"))
        .find(|omp| omp.is_file());
    assert!(
        found.is_some() || std::env::var_os("HOPPER_REQUIRE_OMP").is_none(),
        "omp is not on the PATH"
    );
    found
}

pub fn omp(_test: &str) -> Option<Rig> {
    set_up("").map(|(rig, _)| rig)
}

/// `settings` are the person's own.
pub fn set_up(settings: &str) -> Option<(Rig, Model)> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let program = program()?;
    // Short, because omp puts sockets below it.
    let name = format!(
        "ho-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let folder = std::env::temp_dir().join(name);
    for part in ["work", "files", "home/.omp/agent", "tmp"] {
        fs::create_dir_all(folder.join(part)).expect("a folder");
    }
    let folder = folder.canonicalize().expect("a real path");
    let (model, port) = Model::start();
    let agent = folder.join("home/.omp/agent");
    // Anything is worth shortening, however short.
    let shortens = match settings.contains("compaction:") {
        true => "",
        false => "compaction: {keepRecentTokens: 1}",
    };
    let settings =
        format!("setupVersion: 9999\nmodelRoles: {{default: standin/m}}\n{shortens}\n{settings}");
    fs::write(agent.join("config.yml"), settings).expect("settings");
    let models = format!(
        "providers:\n  standin:\n    baseUrl: http://127.0.0.1:{port}/v1\n    api: openai-completions\n    \
         apiKey: none\n    models:\n      - {{id: m, name: m, contextWindow: 200000, maxTokens: 8000}}\n      \
         - {{id: \"deep:free\", name: deep, reasoning: true, contextWindow: 200000, maxTokens: 8000}}\n      \
         - {{id: small, name: small, reasoning: true, contextWindow: 200000, maxTokens: 8000}}\n      \
         - {{id: flat, name: flat, reasoning: false, contextWindow: 200000, maxTokens: 8000}}\n      \
         - {{id: eyes, name: eyes, input: [text, image], contextWindow: 200000, maxTokens: 8000}}\n"
    );
    fs::write(agent.join("models.yml"), models).expect("a model");

    let path = std::env::var("PATH").expect("a PATH");
    let home = |part: &str| folder.join(part).display().to_string();
    let env = vec![
        ("PATH".to_owned(), path),
        ("HOME".to_owned(), home("home")),
        ("TMPDIR".to_owned(), home("tmp")),
        ("SHELL".to_owned(), "/bin/sh".to_owned()),
        ("LANG".to_owned(), "en_US.UTF-8".to_owned()),
        // The machine's own values would lead out of the test's home.
        ("XDG_CONFIG_HOME".to_owned(), home("home/.config")),
        ("XDG_DATA_HOME".to_owned(), home("home/.data")),
        ("XDG_STATE_HOME".to_owned(), home("home/.state")),
        ("XDG_CACHE_HOME".to_owned(), home("home/.cache")),
        (
            "PI_CODING_AGENT_DIR".to_owned(),
            agent.display().to_string(),
        ),
    ];
    let git = Command::new("git")
        .arg("init")
        .arg("-q")
        .arg(folder.join("work"))
        .status();
    assert!(git.expect("git").success());

    let engine = Recipe::new(program.display().to_string(), env.clone());
    for file in engine.files() {
        let path = folder.join("files").join(file.path);
        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(path, file.contents).expect("a file");
    }
    let rig = Rig {
        engine: Box::new(engine),
        role: Role::Foreman,
        models: Models::default(),
        env: env
            .into_iter()
            .map(|(name, value)| (name.into(), value.into()))
            .collect(),
        patience: Duration::from_secs(30),
        keep: Box::new(Folder(folder.clone())),
        folder,
    };
    Some((rig, model))
}
