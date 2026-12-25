use crate::{Rig, kill, programs_in, until};
use hopper_fake_engine::{Script, Step};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const READY: &[&str] = &["idle", "done"];
/// Longer than any test waits.
const FOR_EVER: Step = Step::Wait(300_000);

/// What an engine does with a post that comes after its turn was stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterStop {
    TakesPosts,
    /// It leaves the post waiting, and reads it with the next words that somebody types at its terminal.
    WaitsForTyping,
}

/// Phase 3's test in docs/plan.md: posts to an idle agent, a busy one and a restarted one, stops a long turn, and reads
/// a plain answer in the ticket.
pub fn phase_3(rig: &Rig, after_stop: AfterStop) {
    let server = rig.serve();
    server.open_floor(&rig.repository).reaches(READY);
    let job = server.open_job(&rig.repository, "avocet");
    job.reaches(READY);

    job.answers("while idle");

    // The turn goes on with the second post, so one answer is for both.
    let long = job.tell(&Script::then_say([Step::Wait(3000)], "not said"));
    job.progress(long, "taken");
    let joined = job.tell(&Script::say("while busy"));
    for post in [long, joined] {
        job.progress(post, "answered");
    }
    job.said_once("while busy");

    let endless = job.tell(&Script::then_say([FOR_EVER], "stopped"));
    job.progress(endless, "taken");
    job.reaches(&["working"]);
    let stopping = Instant::now();
    job.act("/stop");
    job.reaches(READY);
    assert!(stopping.elapsed() < Duration::from_secs(20));
    if after_stop == AfterStop::TakesPosts {
        job.answers("after the stop");
    } else {
        let waits = job.tell(&Script::say("after the stop"));
        std::thread::sleep(Duration::from_secs(3));
        job.reaches(READY);
        job.progress(waits, "posted");
        rig.types_to("job-avocet", &Script::say("typed after the stop").words());
        job.progress(waits, "answered");
    }

    // It dies in the middle of a turn, and the next post comes while nobody is there.
    let cut = job.tell(&Script::then_say([FOR_EVER], "cut off"));
    job.progress(cut, "taken");
    kill(&programs_in(&job.folder()));
    until("the end", || (job.now()["state"] == "ended").then_some(()));
    let waited = job.tell(&Script::say("after the restart"));
    job.act("/restart");
    job.progress(waited, "answered");
    job.said_once("after the restart");

    // A restart that the person asks for, with a turn that runs.
    let cut = job.tell(&Script::then_say([FOR_EVER], "cut again"));
    job.progress(cut, "taken");
    job.act("/restart");
    job.answers("after a restart in a turn");

    // It holds the ticket, so a post there is for it, and its plain answer comes back there.
    let worksite = rig.repository.display().to_string();
    let wanted =
        json!({"worksite": worksite, "title": "Talk", "body": "Say something.", "key": "1"});
    let ticket = server.post("/api/v1/tickets", &wanted);
    let number = ticket["number"].as_i64().expect("a number");
    let act = format!(
        "/api/v1/tickets/{number}/act?worksite={}",
        worksite.replace('/', "%2F")
    );
    server.post(&act, &json!({"action": "promote"}));
    let claim = Step::Call {
        tool: "act_on_ticket".to_owned(),
        arguments: json!({"number": number, "action": "claim"}),
    };
    let post = job.tell(&Script::then_say([claim], "claimed"));
    job.progress(post, "answered");
    let posts = format!("/api/v1/conversations/{}/posts", ticket["conversation_id"]);
    let asked = server.post(
        &posts,
        &json!({"text": Script::say("in the ticket").words()}),
    );
    let answer = until("the answer in the ticket", || {
        let page = server.get(&posts);
        let all = page["posts"].as_array().expect("posts").clone();
        let asked = all
            .iter()
            .find(|post| post["id"] == asked["id"])
            .expect("the post");
        // The foreman of the worksite has a receipt too, and answers nothing.
        let receipts = asked["receipts"].as_array()?;
        let answered = receipts.iter().any(|r| r["progress"] == "answered");
        answered.then(|| all.last().cloned())?
    });
    assert_eq!(answer["text"], "in the ticket");
    assert_eq!(answer["author"]["agent_id"], job.id.as_str());

    let transcript = job.transcript();
    let told = |words: &str| {
        let has = |entry: &&Value| {
            entry["kind"] == "told" && entry["text"].as_str().is_some_and(|t| t.contains(words))
        };
        transcript.iter().filter(has).count()
    };
    for words in [
        "while idle",
        "not said",
        "while busy",
        "stopped",
        "after the stop",
        "cut off",
        "after the restart",
        "cut again",
        "after a restart in a turn",
        "in the ticket",
    ] {
        assert_eq!(told(&format!("\"{words}\"")), 1, "{words}: {transcript:#?}");
    }
    let line = job.line();
    for words in ["not said", "stopped", "cut off", "cut again"] {
        assert!(
            line.iter().all(|post| post["text"] != words),
            "{words}: {line:#?}"
        );
    }
}
