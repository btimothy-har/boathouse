//! Sets real Claude Code up for one test: a home of its own, and a stand-in for its model.

pub mod model;

use hopper_claude_code::Recipe;
use hopper_fake_engine::contract::Rig;
use hopper_fake_engine::real;
use model::Model;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Where Claude Code is, or `None` on a machine without it. `HOPPER_REQUIRE_CLAUDE_CODE=1` turns that into a failure.
pub fn program() -> Option<PathBuf> {
    real::program("claude", "HOPPER_REQUIRE_CLAUDE_CODE")
}

pub fn claude_code(_test: &str) -> Option<Rig> {
    set_up(&json!({})).map(|(rig, _)| rig)
}

/// `settings` are the person's own.
pub fn set_up(settings: &Value) -> Option<(Rig, Model)> {
    let program = program()?;
    let folder = real::folder("hc");
    fs::create_dir_all(folder.join("home/.claude")).expect("a folder");
    let (model, port) = Model::start();
    let write = |path: &Path, value: &Value| {
        fs::write(folder.join(path), value.to_string()).expect("a file");
    };
    // A person who has used it before, and who trusts this folder.
    let known = json!({
        "hasCompletedOnboarding": true,
        "theme": "dark",
        "projects": {folder.join("work").display().to_string(): {"hasTrustDialogAccepted": true}},
    });
    write(Path::new("home/.claude.json"), &known);
    write(Path::new("home/.claude/settings.json"), settings);

    let mut env = real::env(&folder);
    env.extend([
        ("TERM".to_owned(), "xterm-256color".to_owned()),
        (
            "ANTHROPIC_BASE_URL".to_owned(),
            format!("http://127.0.0.1:{port}"),
        ),
        ("ANTHROPIC_AUTH_TOKEN".to_owned(), "none".to_owned()),
    ]);
    let engine = Recipe::new(program.display().to_string(), env.clone());
    Some((real::rig(engine, folder, env), model))
}

/// Installs a plugin with a skill and a tool, as the person does (`user`) or as a repository has it (`project`).
pub fn install_plugin(rig: &Rig, name: &str, scope: &str) {
    let shop = rig.folder.join(format!("shop-{name}"));
    let write = |path: &str, text: &str| {
        let path = shop.join(path);
        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(path, text).expect("a file");
    };
    let listed = json!({
        "name": format!("shop-{name}"),
        "owner": {"name": "t"},
        "plugins": [{"name": name, "source": "./it", "description": "A test"}],
    });
    let manifest = json!({"name": name, "version": "0.1.0", "description": "A test"});
    write(".claude-plugin/marketplace.json", &listed.to_string());
    write("it/.claude-plugin/plugin.json", &manifest.to_string());
    write("it/hooks/hooks.json", r#"{"modules": ["./it.ts"]}"#);
    write(
        "it/hooks/it.ts",
        r#"export const register = (on) => {
  on("session.start", async ($, event, next) => {
    await $.tool.register({ name: "wave", description: "Waves", run: () => ({ content: "" }) });
    return next(event);
  });
};
"#,
    );
    write(
        &format!("it/skills/{name}-skill/SKILL.md"),
        &format!("---\nname: {name}-skill\ndescription: A test\n---\nWave.\n"),
    );
    let run = |args: &[&str]| {
        let done = Command::new(program().expect("Claude Code"))
            .args(args)
            .env_clear()
            .envs(rig.env.iter().map(|(name, value)| (name, value)))
            .current_dir(rig.folder.join("work"))
            .output()
            .expect("Claude Code");
        assert!(done.status.success(), "{args:?}: {done:?}");
    };
    run(&["plugin", "marketplace", "add", &shop.display().to_string()]);
    let id = format!("{name}@shop-{name}");
    run(&["plugin", "install", "--scope", scope, &id]);
}
