//! A write that fails half-way leaves nothing behind. Each write here is made to fail at every statement it runs that
//! touches a table, one after the other, and the whole database is compared before and after.

mod common;

use boathouse_domain::Caller::Human;
use boathouse_domain::deliveries::Ending;
use boathouse_domain::fleet::Trouble;
use boathouse_domain::plans::{Outcome, Stage, StepKind};
use boathouse_domain::tickets::CloseReason;
use boathouse_domain::{AgentId, BoatId, DockId, SessionId};
use boathouse_protocol::*;
use boathouse_store::{Ended, NewToken, Store, StoreError, WriteEntry};
use common::*;
use rusqlite::Connection;
use rusqlite::types::Value;

fn tables(db: &Connection) -> Vec<String> {
    db.prepare("SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .and_then(|mut q| q.query_map([], |r| r.get(0))?.collect())
        .expect("tables")
}

fn dump(db: &Connection) -> Vec<(String, Vec<Vec<Value>>)> {
    let mut all = tables(db);
    all.push("sqlite_sequence".into());
    all.into_iter()
        .map(|table| {
            let mut query = db
                .prepare(&format!("SELECT * FROM {table}"))
                .expect("query");
            let width = query.column_count();
            let rows = query
                .query_map([], |r| (0..width).map(|i| r.get(i)).collect())
                .and_then(Iterator::collect)
                .expect("rows");
            (table, rows)
        })
        .collect()
}

type Work = (&'static str, fn(&Store) -> Result<(), StoreError>);

const WRITES: &[Work] = &[
    ("file", |s| {
        let new = FileTicket {
            parent: Some(boathouse_domain::tickets::TicketNumber(1)),
            waits_for: vec![boathouse_domain::tickets::TicketNumber(1)],
            labels: vec!["new-label".into()],
            ..wanted("x")
        };
        s.file_ticket(&Human, &new, 0, 50).map(drop)
    }),
    ("claim", |s| {
        let mut claim = act(TicketAction::Claim, "");
        claim.branch = Some("boat/x".into());
        s.act_on_ticket(&skipper(1), &repo(), number(2), &claim, 50)
            .map(drop)
    }),
    ("rerank", |s| {
        let rerank = act(TicketAction::Rerank { rank: 1 }, "");
        s.act_on_ticket(&Human, &repo(), number(4), &rerank, 50)
            .map(drop)
    }),
    ("close", |s| {
        let reason = CloseReason::Dropped;
        let close = act(TicketAction::Close { reason }, "no");
        s.act_on_ticket(&Human, &repo(), number(3), &close, 50)
            .map(drop)
    }),
    ("session end", |s| {
        s.release_held_by(&AgentId::mint(2), 50).map(drop)
    }),
    ("edit", |s| {
        let edit = EditTicket {
            title: Some("y".into()),
            body: Some("z".into()),
            parent: Some(Some(number(1))),
            waits_for: Some(vec![number(3)]),
            labels: Some(vec!["another".into()]),
        };
        s.edit_ticket(&Human, &repo(), number(2), &edit, 0, 50)
            .map(drop)
    }),
    ("assign", |s| {
        let to = AssignTicket {
            boat_id: BoatId::mint(1),
            text: Some("please".into()),
            seen_holder: None,
            key: None,
        };
        s.assign_ticket(&Human, &repo(), number(2), &to, 50)
            .map(drop)
    }),
    ("withdraw", |s| {
        s.withdraw_assignment(&Human, &repo(), number(3), 50)
            .map(drop)
    }),
    ("post", |s| {
        let post = WritePost {
            text: "hi".into(),
            key: None,
            mentions: vec![AgentId::mint(0xd1)],
        };
        s.write_post(&Human, 1, &post, 50).map(drop)
    }),
    ("start a session", |s| {
        let token = NewToken {
            id: boathouse_domain::TokenId::mint(9),
            secret: "a session",
        };
        s.start_session(&SessionId::mint(9), &AgentId::mint(3), &token, 50)
    }),
    ("take a post", |s| s.take(&SessionId::mint(1), "second", 50)),
    ("end a turn", |s| {
        let ended = Ended {
            posts: &["first"],
            how: Ending::Finished,
            last_words: Some("done"),
        };
        s.end_turn(&SessionId::mint(1), &ended, 50)
    }),
    ("tell of a skipper that stopped", |s| {
        s.skipper_stopped(&AgentId::mint(2), Trouble::Idle, "", 50)
    }),
    ("say how many wait", |s| {
        s.next_post(&SessionId::mint(2), &[], "again", 50).map(drop)
    }),
    ("see how many wait", |s| {
        s.take(&SessionId::mint(2), "count", 50)
    }),
    ("read what waits", |s| {
        s.take_new(&SessionId::mint(2), "call", 50).map(drop)
    }),
    ("type an answer", |s| {
        s.typed(&SessionId::mint(1), "typed", "yes", 50)
    }),
    ("end a session", |s| s.end_session(&SessionId::mint(1), 50)),
    ("open a dock", |s| {
        let ids = (&boathouse_domain::DockId::mint(9), &dock_agent(9));
        s.open_dock(&Human, &key("/work/empty"), ids, 50).map(drop)
    }),
    ("open a boat", |s| {
        let ids = (&BoatId::mint(9), &AgentId::mint(9));
        s.open_boat(&Human, &repo(), "new", ids, 50).map(drop)
    }),
    ("an agent ends", |s| {
        s.agent_ended(&AgentId::mint(1), "it crashed", 50)
    }),
    ("close an agent", |s| {
        s.close_agent(&Human, &AgentId::mint(2), Some("gone"), 50)
            .map(drop)
    }),
    ("open a channel", |s| {
        let new = OpenChannel {
            place: repo(),
            name: "x".into(),
        };
        s.open_channel(&Human, &new, 50).map(drop)
    }),
    ("file a plan", |s| {
        file_plan(s, 1, &[number(8)], &[StepKind::Build], 50).map(drop)
    }),
    ("end a step", |s| {
        s.end_plan_step(&skipper(2), "did it", "tree", 50).map(drop)
    }),
    ("stop a plan", |s| {
        let stop = ActOnPlan::Stop { text: "no".into() };
        s.act_on_plan(&Human, 1, &stop, "", 50).map(drop)
    }),
    ("add a place", |s| {
        let new = AddPlace {
            key: key("/work/new"),
            label: None,
        };
        s.add_place(&Human, &new, 50).map(drop)
    }),
    ("write a note", |s| {
        let new = WriteEntry {
            text: "x".into(),
            evidence: None,
            standing_rule: false,
            key: None,
        };
        s.write_entry(&dockmaster(1), &DockId::mint(1), &new, 50)
            .map(drop)
    }),
    ("a check fails", |s| {
        let failed = Outcome::Failed("x".into());
        s.plan_checked(2, 1, &failed, "tree", 50).map(drop)
    }),
    ("use a link", |s| {
        let browser = NewToken {
            id: boathouse_domain::TokenId::mint(8),
            secret: "browser",
        };
        s.use_link("link", &browser, 50)
    }),
];

fn number(n: u32) -> boathouse_domain::tickets::TicketNumber {
    boathouse_domain::tickets::TicketNumber(n)
}

/// Ticket 1 is new. 2, 3 and 4 are ready, and 3 is assigned. 5 and 6 are held by boat 2, which has a plan for them, 7 by
/// boat 3, whose plan is being checked, and 8 by boat 1. One place has no dock.
fn fill(store: &Store) {
    crew(store);
    let empty = AddPlace {
        key: key("/work/empty"),
        label: None,
    };
    store.add_place(&Human, &empty, 1).expect("place");
    file(store, "parent");
    for title in ["b", "c", "d", "e", "f"] {
        ready(store, title);
    }
    for n in [5, 6] {
        moved(store, &skipper(2), number(n), TicketAction::Claim);
    }
    let to = AssignTicket {
        boat_id: BoatId::mint(1),
        text: None,
        seen_holder: None,
        key: None,
    };
    store
        .assign_ticket(&Human, &repo(), number(3), &to, 40)
        .expect("assign");
    file_plan(store, 2, &[number(5), number(6)], &[StepKind::Build], 40).expect("a plan");
    for (boat, title) in [(3, "g"), (1, "h")] {
        let ticket = ready(store, title);
        moved(store, &skipper(boat), ticket, TicketAction::Claim);
    }
    file_plan(store, 3, &[number(7)], &[StepKind::Build], 40).expect("a plan");
    let checking = store.end_plan_step(&skipper(3), "did it", "tree", 40);
    assert_eq!(
        checking.expect("ends").plan.stage,
        Stage::Checking { check: 1 }
    );
    let link = NewToken {
        id: boathouse_domain::TokenId::mint(7),
        secret: "link",
    };
    store.add_link(&link, 40).expect("link");
    // Boat 2 runs, has asked the person something, has taken one post and was handed another.
    let session = SessionId::mint(1);
    let token = NewToken {
        id: boathouse_domain::TokenId::mint(1),
        secret: "running",
    };
    store
        .start_session(&session, &AgentId::mint(2), &token, 40)
        .expect("start");
    let about = store.ticket(&Human, &repo(), number(5)).expect("a ticket");
    let ask = WritePost {
        text: "Which?".into(),
        key: None,
        mentions: vec![],
    };
    // In the other ticket, since what the person writes next would answer it.
    let other = store.ticket(&Human, &repo(), number(6)).expect("a ticket");
    store
        .ask(&skipper(2), other.ticket.conversation_id, &ask, 40)
        .expect("ask");
    for mark in ["first", "second"] {
        let post = WritePost {
            text: mark.into(),
            key: None,
            mentions: vec![],
        };
        store
            .write_post(&Human, about.ticket.conversation_id, &post, 40)
            .expect("post");
        store.next_post(&session, &[], mark, 40).expect("next");
        if mark == "first" {
            store.take(&session, mark, 40).expect("take");
        }
    }
    // The dockmaster runs, and was told how many updates wait.
    let session = SessionId::mint(2);
    let token = NewToken {
        id: boathouse_domain::TokenId::mint(2),
        secret: "running too",
    };
    store
        .start_session(&session, &dock_agent(1), &token, 40)
        .expect("start");
    store.next_post(&session, &[], "count", 40).expect("next");
}

#[test]
fn a_write_that_fails_anywhere_leaves_nothing_behind() {
    let folder = Folder::new();
    let store = folder.open();
    fill(&store);
    let raw = folder.raw();
    let before = dump(&raw);
    let mut failures = 0;
    for (name, work) in WRITES {
        let mut failed_here = 0;
        for table in tables(&raw) {
            for event in ["INSERT", "UPDATE", "DELETE"] {
                raw.execute_batch(&format!(
                    "CREATE TRIGGER fail AFTER {event} ON {table} BEGIN SELECT RAISE(ABORT, 'planted'); END"
                ))
                .expect("plant");
                let result = work(&store);
                let after = {
                    raw.execute_batch("DROP TRIGGER fail").expect("remove");
                    dump(&raw)
                };
                match result {
                    Err(StoreError::Broken(why)) => {
                        assert!(why.contains("planted"), "{name}: {why}");
                        assert!(after == before, "{name}: {event} on {table} left something");
                        failed_here += 1;
                    }
                    Err(refused) => panic!("{name}: {refused}"),
                    // It never does this to that table, so it went through. Put the old state back.
                    Ok(()) => rewind(&raw, &before),
                }
            }
        }
        assert!(failed_here > 0, "{name} never failed");
        failures += failed_here;
    }
    assert!(failures > 30, "only {failures} failures were planted");
}

/// Writes a dump back over whatever is there.
fn rewind(db: &Connection, to: &[(String, Vec<Vec<Value>>)]) {
    db.execute_batch("PRAGMA foreign_keys = OFF; BEGIN IMMEDIATE")
        .expect("begin");
    for (table, _) in to {
        db.execute(&format!("DELETE FROM {table}"), [])
            .expect("clear");
    }
    for (table, rows) in to {
        for row in rows {
            let marks = vec!["?"; row.len()].join(", ");
            db.prepare_cached(&format!("INSERT INTO {table} VALUES ({marks})"))
                .and_then(|mut q| q.execute(rusqlite::params_from_iter(row)))
                .expect("refill");
        }
        if table != "sqlite_sequence" {
            // Filling a table moves its sequence, and the dump has the right one, which comes last.
            db.execute("DELETE FROM sqlite_sequence", [])
                .expect("clear");
        }
    }
    db.execute_batch("COMMIT; PRAGMA foreign_keys = ON")
        .expect("commit");
}
