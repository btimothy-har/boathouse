//! What only omp can get wrong. Everything that any engine has to do is in the contract.

use crate::support;
use crate::support::model::{Model, words};
use boathouse_engine::wire::{Ending, TurnEnded};
use boathouse_engine::{Entry, EntryKind, Position};
use boathouse_fake_engine::contract::{Rig, Run};
use boathouse_fake_engine::stand_in::{Heard, RULES};
use boathouse_fake_engine::{Script, Step};
use serde_json::{Value, json};

/// Plays one script to its end and answers with the end and the conversation.
fn play(rig: Rig, script: &Script) -> (Run, TurnEnded, Vec<Entry>) {
    let mut run = rig.start();
    let post = run.server.post(&script.words());
    let end = run.end_of(&post);
    let entries = run.entries(|kind| matches!(kind, EntryKind::Said { .. }));
    (run, end, entries)
}

fn shell(command: &str) -> Step {
    Step::Call {
        tool: "bash".to_owned(),
        arguments: json!({"command": command}),
    }
}

fn returned(entries: &[Entry]) -> Vec<(String, bool)> {
    let results = entries.iter().filter_map(|entry| match &entry.kind {
        EntryKind::Returned { text, failed, .. } => Some((text.clone(), *failed)),
        _ => None,
    });
    results.collect()
}

/// The requests of the session itself: they offer tools, and questions about the model do not.
fn turns(model: &Model) -> Vec<Value> {
    let offers_tools = |request: &Value| request["tools"].as_array().is_some_and(|t| !t.is_empty());
    model.requests().into_iter().filter(offers_tools).collect()
}

#[test]
fn the_rules_are_in_the_system_prompt_and_nothing_else_costs_a_request() {
    let Some((rig, model)) = support::set_up("") else {
        return;
    };
    let (_run, end, _) = play(rig, &Script::say("Done."));
    assert_eq!(end.how, Ending::Finished);
    // A title or a guess at the next message would come right after the turn.
    std::thread::sleep(std::time::Duration::from_secs(2));
    let turns = turns(&model);
    assert_eq!(turns.len(), 1);
    let system: String = turns[0]["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .filter(|message| message["role"] == "system")
        .map(words)
        .collect();
    assert!(system.contains(RULES));
    let probe = "What is 17 times 23?";
    let others: Vec<_> = model
        .requests()
        .into_iter()
        .filter(|request| request["tools"].as_array().is_none_or(Vec::is_empty))
        // omp asks this of a model it does not know, to learn whether it thinks. A known one is never asked.
        .filter(|request| !request["messages"].to_string().contains(probe))
        .collect();
    assert_eq!(others, Vec::<Value>::new());
}

#[test]
fn a_shell_command_cannot_see_the_key() {
    let Some((rig, _model)) = support::set_up("") else {
        return;
    };
    let script = Script::then_say([shell("echo \"key=[$BOATHOUSE_KEY]\"")], "Done.");
    let (_run, _, entries) = play(rig, &script);
    let results = returned(&entries);
    assert!(results[0].0.contains("key=[]"), "{results:?}");
}

#[test]
fn a_tool_the_person_wants_to_be_asked_about_runs_and_a_forbidden_one_does_not() {
    let both = ["prompt", "deny"].map(|policy| {
        let settings = format!("tools: {{approvalMode: always-ask, approval: {{bash: {policy}}}}}");
        std::thread::spawn(move || {
            let (rig, _model) = support::set_up(&settings)?;
            let (_run, _, entries) = play(rig, &Script::then_say([shell("echo RAN")], "Done."));
            Some(returned(&entries))
        })
    });
    let [asked, forbidden] = both.map(|run| run.join().expect("a run"));
    let (Some(asked), Some(forbidden)) = (asked, forbidden) else {
        return;
    };
    assert!(asked[0].0.contains("RAN") && !asked[0].1, "{asked:?}");
    assert!(
        !forbidden[0].0.contains("RAN") || forbidden[0].1,
        "{forbidden:?}"
    );
}

#[test]
fn a_new_conversation_is_told_to_the_server() {
    let Some((rig, _model)) = support::set_up("") else {
        return;
    };
    let (mut run, _, _) = play(rig, &Script::say("One."));
    let first = run.conversation();
    run.terminal.press("/new");
    std::thread::sleep(std::time::Duration::from_millis(300));
    run.terminal.press("\r");
    let second = run.until("another conversation", |heard| {
        heard.iter().find_map(|heard| match heard {
            Heard::Opened(opened) if opened.conversation != first => {
                Some(opened.conversation.clone())
            }
            _ => None,
        })
    });
    let post = run.server.post(&Script::say("Two.").words());
    assert_eq!(run.end_of(&post).answer.as_deref(), Some("Two."));
    let page = run
        .rig
        .engine
        .transcript(&second, Position::default())
        .expect("a page");
    assert!(page.entries.iter().any(|entry| entry.kind
        == EntryKind::Said {
            text: "Two.".into()
        }));
}
