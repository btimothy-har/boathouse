//! The summaries of channels on the built server, which writes them by itself.

use crate::machine::{Home, Server, until};
use hopper_domain::WorksiteKey;
use hopper_fake_engine::Script;
use hopper_store::Store;
use serde_json::json;

const WORKSITE: &str = "/work/repo";

fn say(server: &Server, text: &str) -> i64 {
    let general = &server.get("/api/v1/conversations")["conversations"][0]["id"];
    let path = format!("/api/v1/conversations/{general}/posts");
    let post = server.post(&path, &json!({"text": text}));
    post["id"].as_i64().expect("an id")
}

/// More than stays in a channel as it is. The fake engine then answers with this summary.
fn fill(server: &Server, summary: &str) -> i64 {
    let script = Script::say(&json!({"summary": summary}).to_string());
    say(server, &format!("{}\n{}", script.words(), "a".repeat(7000)));
    let last = say(server, &"b".repeat(7000));
    for n in 0..10 {
        say(server, &format!("new {n}"));
    }
    last
}

#[test]
fn the_server_folds_a_long_channel_by_itself_and_catches_up_when_it_starts() {
    let home = Home::with_agents();
    let summary = || {
        let store = Store::open(&home.path("state/hopper.db")).expect("open");
        let worksite = WorksiteKey::parse(WORKSITE).expect("a worksite");
        store.summaries(&worksite).expect("reads").pop()
    };
    let server = home.serve();
    server.post("/api/v1/worksites", &json!({"key": WORKSITE}));
    let through = fill(&server, "First.");
    let (channel, first) = until("a summary", summary);
    assert_eq!(
        (channel.as_str(), first.text.as_str()),
        ("general", "First.")
    );
    assert_eq!(first.through, through);

    // Whoever looks at the channel in the app sees every post as before.
    let posts = server.get("/api/v1/conversations/1/posts");
    assert_eq!(posts["posts"].as_array().map(Vec::len), Some(12));
    assert_eq!(
        posts["posts"][0]["text"]
            .as_str()
            .map(|text| text.len() > 7000),
        Some(true)
    );

    // The settings name an engine that nobody has, so nothing can be written until that is put right.
    let settings = home.path("config/settings.json");
    let before = std::fs::read_to_string(&settings).ok();
    std::fs::write(&settings, r#"{"engines": {"foreman": "nobody"}}"#).expect("write");
    let through = fill(&server, "Second.");
    assert!(server.stop());
    assert_eq!(summary().expect("the first").1.text, "First.");
    match before {
        Some(before) => std::fs::write(&settings, before).expect("write"),
        None => std::fs::remove_file(&settings).expect("remove"),
    }
    let _server = home.serve();
    let second = until("the next one", || {
        summary().filter(|(_, summary)| summary.text == "Second.")
    });
    assert_eq!(second.1.through, through);
}
