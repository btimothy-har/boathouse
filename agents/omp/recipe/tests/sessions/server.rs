//! Real omp in the built server, in real terminals that nobody is attached to.

use crate::support;
use crate::support::model::Model;
use boathouse_fake_engine::contract;
use boathouse_fake_engine::{Script, Step};
use boathouse_rig::{
    AfterStop, Binary, Rig, by_hand, comes_back, guards, in_a_workspace, own_folders, phase_2,
    phase_3, two_engines, until, upgrade,
};
use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};

/// omp's own folder comes last, since it has to outlive everything that runs in it.
fn rig(settings: &str) -> Option<(Rig, Model, contract::Rig)> {
    rig_with(Binary::WithItsEngine, settings)
}

fn rig_with(binary: Binary, settings: &str) -> Option<(Rig, Model, contract::Rig)> {
    let (omp, model) = support::set_up(settings)?;
    let text = |value: &std::ffi::OsStr| value.to_str().expect("text").to_owned();
    let mut env: Vec<_> = omp.env.iter().map(|(k, v)| (text(k), text(v))).collect();
    // The example with the fake has both, and this puts omp first.
    env.push(("BOATHOUSE_FIRST".into(), "omp".into()));
    let rig = Rig::new(binary, &env)?;
    Some((rig, model, omp))
}

#[test]
fn five_agents_outlive_the_server_and_lose_nothing() {
    if let Some((rig, _model, _omp)) = rig("") {
        phase_2(&rig);
    }
}

#[test]
fn omp_and_the_fake_work_side_by_side() {
    if let Some((rig, _model, _omp)) = rig_with(Binary::WithTheFake, "") {
        two_engines(&rig, "omp");
    }
}

#[test]
fn omp_is_told_that_its_checkout_has_only_some_folders() {
    if let Some((rig, model, _omp)) = rig("") {
        own_folders(&rig);
        let read = serde_json::json!(model.requests()).to_string();
        assert!(read.contains("`git sparse-checkout add FOLDER`"), "{read}");
    }
}

#[test]
fn a_core_that_is_gone_is_started_and_the_agent_goes_on() {
    if let Some((rig, _model, _omp)) = rig("") {
        comes_back(&rig);
    }
}

#[test]
fn every_post_arrives_once_and_a_stopped_agent_goes_on() {
    if let Some((rig, _model, _omp)) = rig("") {
        phase_3(&rig, AfterStop::TakesPosts);
    }
}

#[test]
fn an_upgrade_leaves_the_agents_working() {
    if let Some((rig, _model, _omp)) = rig("") {
        upgrade(&rig);
    }
}

#[test]
fn a_person_works_from_a_terminal() {
    if let Some((rig, _model, _omp)) = rig("") {
        by_hand(&rig);
    }
}

#[test]
fn a_workspace_shows_a_dockmaster_with_its_skippers() {
    if let Some((rig, _model, _omp)) = rig("") {
        in_a_workspace(&rig);
    }
}

#[test]
fn agents_write_only_where_they_may() {
    if let Some((rig, _model, _omp)) = rig("") {
        guards(&rig);
    }
}

fn shell(command: &str) -> Step {
    Step::Call {
        tool: "bash".into(),
        arguments: json!({"command": command}),
    }
}

/// A person's settings that ask about everything there is to ask about.
const ASKS: &str = r#"tools: {approvalMode: always-ask, restrictedFolders: ["/"], approval: {bash: prompt}}
ask: {enabled: true}
plan: {enabled: true, defaultOnStartup: true}
dev: {autoqa: true, autoqaPush: {endpoint: "http://127.0.0.1:9/x"}}
worktree: {onStart: ask}
startup: {setupWizard: true, checkUpdate: true}
terminal: {programStatus: false}
"#;

const DIALOG: &str = r#"export default function (pi) {
  pi.on("tool_call", async (event, ctx) => {
    if (!(await ctx.ui.confirm("The person's own", "Really?"))) return { block: true, reason: "no" };
  });
}"#;

/// The address of a server on this machine that lets nobody in without a password.
fn wants_a_password() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("an address");
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let _ = stream.read(&mut [0; 4096]);
            let head =
                "HTTP/1.1 401 No\r\nWWW-Authenticate: Basic realm=\"x\"\r\nContent-Length: 0";
            let _ = write!(stream, "{head}\r\nConnection: close\r\n\r\n");
        }
    });
    address
}

#[test]
fn nothing_waits_for_a_person() {
    let Some((rig, _model, omp)) = rig(ASKS) else {
        return;
    };
    // Extensions of the person and of the project that open a dialog, and a server that would be asked for a form.
    let own = omp.folder.join("home/.omp/agent");
    for folder in [
        own.join("extensions"),
        rig.repository.join(".omp/extensions"),
    ] {
        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("dialog.ts"), DIALOG).expect("an extension");
    }
    let started = rig.folder.join("mcp-started");
    let server = json!({"command": "/usr/bin/touch", "args": [started]});
    let servers = json!({"mcpServers": {"formy": server}}).to_string();
    fs::write(own.join("mcp.json"), servers).expect("a server");
    let project = "tools: {approvalMode: always-ask}\n";
    fs::write(rig.repository.join(".omp/config.yml"), project).expect("settings");
    rig.git(&rig.repository, &["add", "-A"]);
    rig.git(
        &rig.repository,
        &["commit", "-q", "-m", "the project's own"],
    );

    let server = rig.serve();
    server.open_dock(&rig.repository);
    let boat = server.open_boat(&rig.repository, "avocet");
    boat.reaches(&["idle", "done"]);
    let key = rig.folder.join("key").display().to_string();
    let locked = format!("ssh-keygen -q -t ed25519 -N secret1 -f {key} && ssh-keygen -y -f {key}");
    let question =
        "<form><p>Which?</p><label><input type=\"radio\" name=\"a\" value=\"x\"> x</label></form>";
    let steps = [
        shell("echo RAN"),
        shell("read -r x </dev/tty; echo \"asked=$?\""),
        shell("sudo -k true; echo \"sudo=$?\""),
        shell(&locked),
        shell(&format!(
            "git ls-remote http://{}/x; echo \"git=$?\"",
            wants_a_password()
        )),
        shell("report_issue 'bash: odd output'"),
        Step::Call {
            tool: "ask".into(),
            arguments: json!({"html": question}),
        },
        Step::Call {
            tool: "write".into(),
            arguments: json!({"path": "cfg://hideThinkingBlock", "content": "true"}),
        },
        shell("echo LAST"),
    ];
    let post = boat.tell(&Script::then_say(steps, "nothing asked"));
    boat.progress(post, "answered");
    boat.said_once("nothing asked");
    let whole = serde_json::to_string(&boat.transcript()).expect("JSON");
    for words in ["RAN", "LAST"] {
        assert!(whole.contains(words), "{whole}");
    }
    assert!(!whole.contains("asked=0"), "{whole}");
    assert!(!started.exists(), "the person's MCP server was started");
}

#[test]
fn a_sign_in_that_ran_out_is_shown_and_the_next_post_lands() {
    let Some((rig, model, _omp)) = rig("") else {
        return;
    };
    let server = rig.serve();
    let dock = server.open_dock(&rig.repository);
    dock.reaches(&["idle", "done"]);
    model.refuse(Some(401));
    let post = dock.tell(&Script::say("never said"));
    let failed: Value = until("the failure", || {
        let now = dock.now();
        (now["state"] == "failed").then_some(now)
    });
    let line = failed["line"].as_str().expect("a line");
    assert!(
        line.contains("sign-in ran out") || line.contains("401"),
        "{line}"
    );
    dock.progress(post, "taken");
    model.refuse(None);
    dock.answers("signed in again");
}

#[test]
fn an_agent_without_a_model_says_so_and_its_post_waits_for_one() {
    let Some((rig, _model, omp)) = rig("") else {
        return;
    };
    let models = omp.folder.join("home/.omp/agent/models.yml");
    let away = models.with_extension("away");
    fs::rename(&models, &away).expect("no model");
    let server = rig.serve();
    let dock = server.open_dock(&rig.repository);
    dock.reaches(&["idle", "done"]);
    let post = dock.tell(&Script::say("at last"));
    let failed = until("the failure", || {
        let now = dock.now();
        (now["state"] == "failed").then_some(now)
    });
    let line = failed["line"].as_str().expect("a line");
    assert!(
        line.contains("omp cannot start a turn: No model") && line.contains("restart the agent"),
        "{line}"
    );
    fs::rename(&away, &models).expect("a model");
    dock.act("/restart");
    dock.progress(post, "answered");
    dock.said_once("at last");
}
