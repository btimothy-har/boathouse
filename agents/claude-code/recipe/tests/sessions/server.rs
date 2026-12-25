//! Real Claude Code in the built server, in real terminals that nobody is attached to.

use crate::support;
use boathouse_fake_engine::contract;
use boathouse_fake_engine::{Script, Step};
use boathouse_rig::{
    AfterStop, Binary, Rig, by_hand, comes_back, guards, in_a_workspace, own_folders, phase_2,
    phase_3, upgrade,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const WITH_CLAUDE_CODE: Binary = Binary::Example {
    package: "boathouse-claude-code",
    name: "claude-code-boathouse",
};

/// Claude Code's own folder comes last, since it has to outlive everything that runs in it.
fn rig() -> Option<(Rig, contract::Rig)> {
    let (own, _) = support::set_up(&json!({}))?;
    let text = |value: &std::ffi::OsStr| value.to_str().expect("text").to_owned();
    let env: Vec<_> = own.env.iter().map(|(k, v)| (text(k), text(v))).collect();
    // A server that the system keeps running knows only what a login shell and the person's files say.
    let model = env
        .iter()
        .filter(|(name, _)| name.starts_with("ANTHROPIC_"));
    let model: BTreeMap<_, _> = model.cloned().collect();
    let settings = own.folder.join("home/.claude/settings.json");
    std::fs::write(settings, json!({ "env": model }).to_string()).expect("settings");
    let rig = Rig::new(WITH_CLAUDE_CODE, &env)?;
    // The person trusts their repository and the test's folder. Nothing says so for the copies of a repository.
    let file = own.folder.join("home/.claude.json");
    let known = std::fs::read_to_string(&file).expect("what it knows");
    let mut known: Value = serde_json::from_str(&known).expect("JSON");
    for folder in [&rig.repository, &rig.folder] {
        known["projects"][folder.display().to_string()] = json!({"hasTrustDialogAccepted": true});
    }
    std::fs::write(file, known.to_string()).expect("a file");
    Some((rig, own))
}

#[test]
fn five_agents_outlive_the_server_and_lose_nothing() {
    if let Some((rig, _own)) = rig() {
        phase_2(&rig);
    }
}

#[test]
fn a_core_that_is_gone_is_started_and_the_agent_goes_on() {
    if let Some((rig, _own)) = rig() {
        comes_back(&rig);
    }
}

#[test]
fn every_post_arrives_once_and_a_stopped_agent_goes_on_when_somebody_types() {
    if let Some((rig, _own)) = rig() {
        phase_3(&rig, AfterStop::WaitsForTyping);
    }
}

#[test]
fn an_upgrade_leaves_the_agents_working() {
    if let Some((rig, _own)) = rig() {
        upgrade(&rig);
    }
}

#[test]
fn a_person_works_from_a_terminal() {
    if let Some((rig, _own)) = rig() {
        by_hand(&rig);
    }
}

#[test]
fn a_workspace_shows_a_dockmaster_with_its_skippers() {
    if let Some((rig, _own)) = rig() {
        in_a_workspace(&rig);
    }
}

#[test]
fn agents_write_only_where_they_may() {
    if let Some((rig, _own)) = rig() {
        guards(&rig);
    }
}

#[test]
fn copies_go_where_a_place_wants_them_with_the_folders_it_names() {
    if let Some((rig, _own)) = rig() {
        own_folders(&rig);
    }
}

fn shell(command: &str) -> Step {
    Step::Call {
        tool: "Bash".to_owned(),
        arguments: json!({"command": command, "description": "A test"}),
    }
}

const COMMIT: &str = "echo new > new.txt; git add new.txt; \
     git -c user.name=t -c user.email=t@example.com commit -qm New";

#[test]
fn a_closed_boat_leaves_what_its_subagent_did_on_a_branch_and_no_copy() {
    let Some((rig, _own)) = rig() else {
        return;
    };
    let server = rig.serve();
    server.open_dock(&rig.repository);
    let boat = server.open_boat(&rig.repository, "avocet");
    boat.reaches(&["idle", "done"]);
    let folder = boat.folder();
    let task = json!({
        "description": "A test",
        "prompt": Script::then_say([shell(COMMIT)], "Changed it.").words(),
        "subagent_type": "general-purpose",
        "isolation": "worktree",
    });
    let delegate = Step::Call {
        tool: "Agent".to_owned(),
        arguments: task,
    };
    let post = boat.tell(&Script::then_say(
        [shell("git branch by-hand"), delegate],
        "handed out",
    ));
    boat.progress(post, "answered");
    boat.said_once("handed out");
    // The server clears away what is written down here, once nobody has used it for long. An older git writes nothing.
    let state = folder.ancestors().nth(3).expect("the server's own folder");
    let record = std::fs::read_to_string(state.join("touched.log")).unwrap_or_default();
    if record.contains("\"by-hand\"") {
        assert!(record.contains("\"worktree-agent-"), "{record}");
    }
    let theirs = rig.repository.join(".claude");
    assert!(
        !theirs.exists(),
        "a copy was made in the person's own folder"
    );
    let closed = boat.act("/close");
    assert_eq!(closed["state"], "closed", "{closed}");
    assert!(!folder.exists());

    let git = |args: &[&str]| rig.git(&rig.repository, args);
    let worktrees = git(&["worktree", "list"]);
    assert!(
        !worktrees.contains(&folder.display().to_string()),
        "{worktrees}"
    );
    let branches = git(&["branch", "--format=%(refname:short)"]);
    let has_it = |branch: &&str| git(&["ls-tree", "--name-only", branch]).contains("new.txt");
    assert_eq!(branches.lines().filter(has_it).count(), 1, "{branches}");
}
