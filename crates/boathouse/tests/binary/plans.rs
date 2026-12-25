//! Float plans on the built server: a skipper's calls, checks in a real repository, and the person's answers.

use crate::machine::{Answer, Home, Server, send, until};
use boathouse_domain::{AgentId, BoatId, DockId, PlaceKey, SessionId, TokenId};
use boathouse_store::{CopyRecord, NewToken, Store};
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

fn git(folder: &Path, args: &[&str]) {
    let done = Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.net"])
        .args(args)
        .current_dir(folder)
        .output()
        .expect("run git");
    assert!(done.status.success(), "{args:?}: {done:?}");
}

/// A checker's part, as a criterion that the fake engine follows when it is asked to check.
fn plays(answer: &str) -> String {
    format!("PLAY {}", json!({"say": answer}))
}

struct Boat {
    home: Home,
    server: Server,
    calls: std::cell::Cell<u32>,
}

impl Boat {
    /// A dockmaster and a skipper that holds ticket 1, in a repository with something to check.
    fn new() -> Self {
        let home = Home::with_agents();
        let folder = home.path("repo");
        std::fs::create_dir(&folder).expect("a folder");
        git(&folder, &["init", "-q", "-b", "main"]);
        git(&folder, &["commit", "-q", "--allow-empty", "-m", "first"]);
        git(&folder, &["switch", "-q", "-c", "boat/one"]);
        std::fs::write(folder.join("sum.txt"), "2 + 2 = 5\n").expect("a file");
        let server = home.serve();
        let key = folder.display().to_string();
        server.post("/api/v1/places", &json!({"key": key}));
        let ticket = json!({"place": key, "title": "Work", "body": "Do it."});
        server.post("/api/v1/tickets", &ticket);
        let place = PlaceKey::parse(&key).expect("a place");
        let store = Store::open(&home.path("state/boathouse.db")).expect("open");
        let (dock, boat) = (DockId::mint(1), BoatId::mint(1));
        let agents = [AgentId::mint(1), AgentId::mint(2)];
        store
            .record_dock(&dock, &place, &agents[0], 1)
            .expect("a dock");
        store
            .record_boat(&boat, &dock, "swift", &agents[1], 1)
            .expect("a boat");
        let copy = CopyRecord {
            path: key.clone(),
            branch: "boat/one".into(),
            base: "refs/heads/main".into(),
            subfolder: None,
        };
        store.keep_copy(&boat, &copy, 1).expect("a copy");
        for (n, agent) in (1..).zip(&agents) {
            let token = NewToken {
                id: TokenId::mint(n),
                secret: ["dockmaster", "skipper"][n as usize - 1],
            };
            let started = store.start_session(&SessionId::mint(n), agent, "fake", &token, 60);
            started.expect("a session");
        }
        let boat = Self {
            home,
            server,
            calls: 0.into(),
        };
        boat.good(
            "dockmaster",
            "act_on_ticket",
            json!({"number": 1, "action": "promote"}),
        );
        boat.good(
            "skipper",
            "act_on_ticket",
            json!({"number": 1, "action": "claim"}),
        );
        boat
    }

    fn call(&self, who: &str, tool: &str, arguments: Value) -> (bool, String) {
        self.calls.set(self.calls.get() + 1);
        let call = format!("c{}", self.calls.get());
        let answer = self.send(who, &call, tool, &arguments).json();
        let said = answer["text"].as_str().expect("words").to_owned();
        (answer["failed"] == json!(true), said)
    }

    fn send(&self, who: &str, call: &str, tool: &str, arguments: &Value) -> Answer {
        let key = format!("Authorization: Bearer {who}");
        let body =
            json!({"call": call, "name": tool, "arguments": arguments, "by_subagent": false});
        let host = &self.server.host;
        send(host, "POST", "/agent/v1/tool", &[&key], Some(&body)).expect("an answer")
    }

    fn good(&self, who: &str, tool: &str, arguments: Value) -> String {
        let (failed, said) = self.call(who, tool, arguments);
        assert!(!failed, "{tool}: {said}");
        said
    }

    fn file(&self, criterion: &str) {
        let step = json!({"kind": "build", "goal": "add", "criteria": [criterion]});
        let plan = json!({"goals": ["sums are right"], "tickets": [1], "steps": [step]});
        self.good("skipper", "file_plan", plan);
    }

    fn end(&self) {
        let said = self.good("skipper", "end_step", json!({"result": "I added"}));
        assert!(said.contains("being checked"), "{said}");
    }

    fn plan(&self) -> Value {
        self.server.get("/api/v1/plans?over=true")["plans"][0].clone()
    }

    fn after_check(&self) -> Value {
        until("the result", || {
            Some(self.plan()).filter(|plan| plan["stage"] != "checking")
        })
    }

    fn act(&self, action: Value) -> Answer {
        let path = format!("/api/v1/plans/{}/act", self.plan()["id"]);
        self.server.ask("POST", &path, Some(&action))
    }
}

#[test]
fn a_planted_bug_is_found_and_the_person_decides_when_it_is_not_fixed() {
    let boat = Boat::new();
    let fault = json!({"wrong": "2 + 2 is not 5", "how_to_see": "cat sum.txt", "reproduced": true});
    let finds = json!({"blocking": [fault], "suggestions": [], "fixes": []});
    boat.file(&plays(&finds.to_string()));
    boat.end();
    let plan = boat.after_check();
    assert_eq!(plan["stage"], "working");
    assert_eq!(plan["steps"][0]["items"][0]["text"], "2 + 2 is not 5");
    // The skipper reads which kind it is.
    let read = boat.good("skipper", "read_plan", json!({}));
    let evidence = r#""evidence":{"seen":"reproduced","how":"cat sum.txt"}"#;
    assert!(read.contains(evidence), "{read}");
    let (failed, said) = boat.call("skipper", "end_step", json!({"result": "so?"}));
    assert!(failed && said.contains("B1"), "{said}");
    let finish = json!({"number": 1, "action": "finish", "text": "done"});
    let (failed, said) = boat.call("skipper", "act_on_ticket", finish.clone());
    assert!(failed && said.contains("your plan"), "{said}");

    let decline = json!({"answers": [{"item": "B1", "answer": "declined", "text": "it is 5"}]});
    boat.good("skipper", "answer_items", decline);
    let said = boat.good("skipper", "end_step", json!({"result": "it is 5"}));
    assert!(said.contains("held"), "{said}");
    let held = boat.server.get("/api/v1/waiting")["plans"][0].clone();
    assert_eq!(held["because"]["kind"], "declined");
    // The dockmaster is told how many updates wait, and reads them when that suits it.
    let key = "Authorization: Bearer dockmaster";
    let ask = json!({"holding": []});
    let host = &boat.server.host;
    let line = send(host, "POST", "/agent/v1/next", &[key], Some(&ask));
    let line = line.expect("an answer").json();
    let line = line["text"].as_str().expect("words");
    // Nothing here answers for the terminals, so how the boat is cannot be told.
    let count = "from Boathouse]\n2 updates: 1 ticket claimed, 1 plan held. Boats: 1 cannot be seen. \
                 Finish with the person first";
    assert!(line.contains(count), "{line}");
    let news = boat.good("dockmaster", "read_posts", json!({}));
    assert!(news.contains("plan of swift is held"), "{news}");

    let hold = held["hold"].as_u64().expect("a number");
    let old = boat.act(json!({"action": "approve", "hold": hold + 1}));
    old.refused(409, "conflict");
    boat.act(json!({"action": "refuse", "hold": hold}))
        .refused(400, "invalid");
    let refuse = json!({"action": "refuse", "hold": hold, "text": "It is 4."});
    assert_eq!(boat.act(refuse).json()["stage"], "working");
    assert_eq!(boat.server.get("/api/v1/waiting")["plans"], json!([]));
    let news = boat.good("skipper", "read_posts", json!({}));
    assert!(news.contains("It is 4."), "{news}");

    // The second look is played from what the skipper says about its fix.
    let fixes = r#"{"blocking": [], "suggestions": [], "fixes": [{"item": "B1", "fixed": true, "remark": "4"}]}"#;
    std::fs::write(boat.home.path("repo/sum.txt"), "2 + 2 = 4\n").expect("a file");
    let fixed = json!({"answers": [{"item": "B1", "answer": "fixed", "text": plays(fixes)}]});
    boat.good("skipper", "answer_items", fixed);
    boat.end();
    let plan = boat.after_check();
    assert_eq!(
        (&plan["stage"], &plan["steps"][0]["ended"]["how"]),
        (&json!("finished"), &json!("passed"))
    );
    boat.good("skipper", "act_on_ticket", finish);
}

#[test]
fn a_checker_that_crashes_or_runs_too_long_never_counts_as_a_pass() {
    for (part, why) in [
        (plays("I crashed"), "schema"),
        (
            format!("PLAY {}", json!({"steps": [{"wait": 61 * 60 * 1000}]})),
            "in time",
        ),
    ] {
        let boat = Boat::new();
        boat.file(&part);
        boat.end();
        let plan = boat.after_check();
        assert_eq!(
            (&plan["stage"], &plan["steps"][0]["ended"]),
            (&json!("held"), &Value::Null)
        );
        let because = &plan["because"];
        assert_eq!(because["kind"], "check_failed");
        assert!(
            because["why"].as_str().expect("words").contains(why),
            "{because}"
        );

        let hold = &plan["hold"];
        let approve = json!({"boat": "swift", "hold": hold, "answer": "approve"});
        let (failed, said) = boat.call("dockmaster", "answer_hold", approve);
        assert!(failed && said.contains("say why it may pass"), "{said}");
        let again = json!({"boat": "swift", "hold": hold, "answer": "continue"});
        boat.good("dockmaster", "answer_hold", again);
        assert_eq!(boat.after_check()["stage"], "held");
        let hold = boat.plan()["hold"].clone();
        let why = "I ran its tests myself";
        let approve = json!({"boat": "swift", "hold": hold, "answer": "approve", "text": why});
        boat.good("dockmaster", "answer_hold", approve);
        assert_eq!(
            boat.plan()["steps"][0]["ended"],
            json!({"how": "approved", "by": "dockmaster", "text": why})
        );
    }
}

#[test]
fn a_call_that_comes_again_moves_a_plan_once_and_nobody_else_reads_it() {
    let boat = Boat::new();
    let step = json!({"kind": "research", "goal": "look around"});
    let plan = json!({"goals": ["g"], "tickets": [1], "steps": [step, step]});
    let twice = |call: &str, tool: &str, arguments: &Value| {
        let [first, second] = [(); 2].map(|()| boat.send("skipper", call, tool, arguments).json());
        assert_eq!((&first, &first["failed"]), (&second, &json!(false)));
    };
    twice("file", "file_plan", &plan);
    twice("end", "end_step", &json!({"result": "seen"}));
    let shown = boat.plan();
    assert_eq!(
        (
            &shown["steps"][0]["ended"]["how"],
            &shown["steps"][1]["ended"]
        ),
        (&json!("unchecked"), &Value::Null)
    );
    let stop = json!({"boat": "swift", "reason": "not needed"});
    boat.good("dockmaster", "stop_plan", stop);
    assert_eq!(boat.server.get("/api/v1/plans"), json!({"plans": []}));
    let path = format!("/api/v1/plans/{}", shown["id"]);
    assert_eq!(boat.server.get(&path)["stage"], "stopped");
    boat.server
        .plain("GET", &path, &[])
        .refused(401, "unauthorized");
    let key = ["Authorization: Bearer skipper"];
    boat.server
        .plain("GET", &path, &key)
        .refused(403, "forbidden");
    boat.server
        .ask("GET", "/api/v1/plans/99", None)
        .refused(404, "not_found");
}

#[test]
fn an_agent_whose_conversation_was_shortened_hears_where_it_stands() {
    let boat = Boat::new();
    let ask = |who: &str, path: &str, body: Value| {
        let key = format!("Authorization: Bearer {who}");
        let answer = send(&boat.server.host, "POST", path, &[&key], Some(&body));
        answer.expect("an answer").json()
    };
    let told = |who: &str| {
        let answer = ask(who, "/agent/v1/compacted", json!({}));
        answer["text"].as_str().expect("words").to_owned()
    };
    let says = |said: &str, lines: &[&str]| {
        for line in lines {
            assert!(said.contains(line), "no {line:?} in {said}");
        }
    };
    let note = |text: &str, holds: bool| {
        let note = json!({"text": text, "standing_rule": holds});
        boat.good("dockmaster", "write_note", note);
    };
    note("Merge on Fridays only.", true);
    note("The person wants sums in base ten.", false);
    boat.good("dockmaster", "read_posts", json!({}));
    boat.file(&plays("I crashed"));
    boat.end();
    boat.after_check();
    let question = json!({"text": "Which sum?"});
    boat.good("skipper", "ask_dockmaster", question);
    let question = json!({"ticket": 1, "text": "Is base ten right?"});
    boat.good("dockmaster", "ask_person", question);
    let later =
        json!({"title": "Later", "body": "Not now.", "waits_for": [1], "labels": ["after-may"]});
    boat.good("dockmaster", "file_ticket", later);

    let held = "step 1 of 1 (add): held, because the check gave no result";
    let said = told("dockmaster");
    says(
        &said,
        &[
            "Standing rules (search_notes):\n- [1] Merge on Fridays only.\n\n",
            "- swift asks you in ticket #1: Which sum?\n",
            "- you asked the person in ticket #1: Is base ten right?\n",
            &format!("Held plans (read_plan):\n- swift, {held}"),
            "holds #1; its plan is held",
            "(list_tickets):\n- #1 claimed, held by swift: Work\n- #2 new, waits for #1, after-may: Later\n",
            "Not read yet (read_posts):\n- 2 updates: 1 plan held, 1 question",
            "Newest notes (search_notes):\n- [2] The person wants sums in base ten.\n",
        ],
    );
    let said = told("skipper");
    says(
        &said,
        &[
            "Your tickets (read_ticket):\n- ticket #1 Work: you hold it",
            &format!("Your plan (read_plan):\n- {held}"),
            "- its goals: sums are right\n",
            "- you asked your dockmaster in ticket #1: Which sum?",
        ],
    );
    assert!(!said.contains("Fridays") && !said.contains("base ten"));

    // A session that goes on from another one hears the same, and the first one of all hears nothing.
    let opens = |who: &str| {
        let opened = json!({"conversation": "x"});
        ask(who, "/agent/v1/session", opened)["state"].clone()
    };
    for who in ["dockmaster", "skipper"] {
        assert_eq!(opens(who), Value::Null);
        assert_eq!(opens(who), json!(told(who)));
    }
}

#[test]
fn a_skipper_is_reminded_of_its_plan_when_it_claims_and_not_once_it_has_one() {
    let boat = Boat::new();
    let claim = |branch: &str| {
        let again = json!({"number": 1, "action": "claim", "branch": branch});
        boat.good("skipper", "act_on_ticket", again)
    };
    assert!(claim("one").contains("file_plan"));
    boat.file("it adds up");
    let said = claim("two");
    assert!(!said.contains("file_plan"), "{said}");
}

#[test]
fn a_skippers_question_goes_to_its_dockmaster_in_the_ticket() {
    let boat = Boat::new();
    boat.good("dockmaster", "read_posts", json!({}));
    boat.good("skipper", "ask_dockmaster", json!({"text": "Which sum?"}));
    // It waits for its dockmaster, and so for nobody else.
    let waiting = boat.server.get("/api/v1/waiting");
    assert_eq!(waiting["asks"], json!([]));
    let news = boat.good("dockmaster", "read_posts", json!({}));
    assert!(news.contains("in ticket #1]\nWhich sum?"), "{news}");
    let answer = json!({"ticket": 1, "text": "The first."});
    boat.good("dockmaster", "post", answer);
    let news = boat.good("skipper", "read_posts", json!({}));
    assert!(news.contains("from the dockmaster") && news.contains("The first."));
}

#[test]
fn a_dockmaster_starts_with_the_standing_rules_and_is_told_to_look_at_finished_work() {
    let boat = Boat::new();
    let note = |text: &str, holds: bool| {
        let note = json!({"text": text, "standing_rule": holds});
        boat.good("dockmaster", "write_note", note);
    };
    note("Merge on Fridays only.", true);
    note("Swift is fast.", false);
    let rules = |who: &str| {
        let key = format!("Authorization: Bearer {who}");
        let opened = json!({"conversation": "x"});
        let host = &boat.server.host;
        let brief = send(host, "POST", "/agent/v1/session", &[&key], Some(&opened));
        let brief = brief.expect("an answer").json();
        brief["rules"].as_str().expect("rules").to_owned()
    };
    let said = rules("dockmaster");
    assert!(said.ends_with("] Merge on Fridays only.\n") && !said.contains("Swift is fast"));
    assert!(!rules("skipper").contains("Fridays"));

    let finish = json!({"number": 1, "action": "finish", "text": "All done."});
    boat.good("skipper", "act_on_ticket", finish);
    let news = boat.good("dockmaster", "read_posts", json!({}));
    assert!(
        news.contains("All done.\n(Look at the change itself"),
        "{news}"
    );
}

#[test]
fn what_a_dockmaster_read_in_the_ticket_is_news_no_longer() {
    let boat = Boat::new();
    let finish = json!({"number": 1, "action": "finish", "text": "All done."});
    boat.good("skipper", "act_on_ticket", finish);
    let there = boat.good("dockmaster", "read_posts", json!({"ticket": 1}));
    assert!(
        there.contains("All done.") && there.ends_with("not only at this report.)"),
        "{there}"
    );
    let news = boat.good("dockmaster", "read_posts", json!({}));
    assert_eq!(news, "There are no new posts for you.");
    let again = boat.good("dockmaster", "read_posts", json!({"ticket": 1}));
    assert!(
        again.contains("All done.") && !again.contains("(Look at"),
        "{again}"
    );
}

#[test]
fn a_dockmaster_is_told_to_answer_the_person_where_they_wrote() {
    let boat = Boat::new();
    let hint = "\n(The person reads your answer there, not in this chat: write it with post.)";
    let ask = |text: &str| {
        let general = boat.server.get("/api/v1/conversations")["conversations"][0]["id"].clone();
        let path = format!("/api/v1/conversations/{general}/posts");
        boat.server.post(&path, &json!({"text": text}));
    };
    ask("How far are we?");
    let news = boat.good("dockmaster", "read_posts", json!({}));
    let expected = format!("[from the person, in #general]\nHow far are we?{hint}\n\n[");
    assert!(news.starts_with(&expected), "{news}");
    ask("And now?");
    let there = json!({"channel": "general"});
    let first = boat.good("dockmaster", "read_posts", there.clone());
    assert!(first.ends_with(hint), "{first}");
    let again = boat.good("dockmaster", "read_posts", there);
    assert!(!again.contains(hint), "{again}");
}
