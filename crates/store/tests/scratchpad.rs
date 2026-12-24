//! The dockmaster's notes.

mod common;

use boathouse_domain::Caller::Human;
use boathouse_domain::DockId;
use boathouse_domain::RefusalKind::{Conflict, Forbidden, NotFound};
use boathouse_protocol::{StrikeEntry, WriteEntry};
use boathouse_store::{EntrySearch, Store};
use common::*;

fn note(text: &str, standing_rule: bool) -> WriteEntry {
    WriteEntry {
        text: text.into(),
        evidence: Some("said so".into()),
        standing_rule,
        key: None,
    }
}

fn write(store: &Store, dock: u64, text: &str) -> i64 {
    store
        .write_entry(
            &dockmaster(dock),
            &DockId::mint(dock),
            &note(text, false),
            5,
        )
        .expect("write")
        .id
}

fn found(store: &Store, dock: u64, search: &EntrySearch) -> Vec<i64> {
    let entries = store
        .search_entries(&dockmaster(dock), &DockId::mint(dock), search)
        .expect("search")
        .entries;
    assert!(entries.iter().all(|e| e.evidence.is_none()));
    entries.iter().map(|e| e.id).collect()
}

#[test]
fn docks_in_one_place_share_their_notes() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let order = write(&store, 1, "Propose the landing order");
    let retry = write(&store, 2, "Raise the retry limit");
    let there = write(&store, 3, "Another place's order");
    let everything = EntrySearch::default();
    assert_eq!(found(&store, 1, &everything), [retry, order]);
    assert_eq!(found(&store, 3, &everything), [there]);
    let rough = EntrySearch {
        text: Some("limt".into()),
        ..EntrySearch::default()
    };
    assert_eq!(found(&store, 1, &rough), [retry]);

    let read = store
        .read_entries(&dockmaster(1), &DockId::mint(1), &[retry, there, order])
        .expect("read");
    assert_eq!(
        read.entries.iter().map(|e| e.id).collect::<Vec<_>>(),
        [retry, order]
    );
    assert_eq!(read.entries[0].evidence.as_deref(), Some("said so"));
    let all = store.all_entries(&Human, &DockId::mint(1)).expect("read");
    assert_eq!(
        all.entries.iter().map(|e| e.id).collect::<Vec<_>>(),
        [order, retry]
    );
    assert_eq!(
        refused(store.search_entries(&Human, &DockId::mint(1), &everything)),
        Forbidden
    );
}

#[test]
fn a_struck_entry_stays_and_makes_room() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let dock = DockId::mint(1);
    let ids: Vec<i64> = (0..50)
        .map(|n| write(&store, 1, &format!("note {n}")))
        .collect();
    let more = store.write_entry(&dockmaster(2), &DockId::mint(2), &note("x", false), 6);
    assert_eq!(refused(more), Conflict);
    let why = StrikeEntry {
        reason: " merged\nin #3 ".into(),
    };
    let strike = |id| store.strike_entry(&dockmaster(1), &dock, id, &why, 7);
    let struck = strike(ids[0]).expect("strike");
    assert_eq!(
        (struck.struck_at, struck.struck_reason.as_deref()),
        (Some(7), Some("merged in #3"))
    );
    assert_eq!(refused(strike(ids[0])), Conflict);
    assert_eq!(refused(strike(9999)), NotFound);
    store
        .write_entry(&dockmaster(1), &dock, &note("a rule", true), 8)
        .expect("room again");

    let page = store
        .search_entries(&dockmaster(1), &dock, &EntrySearch::default())
        .expect("search");
    assert_eq!((page.entries.len(), page.more), (10, 40));
    let rules = EntrySearch {
        standing_rules_only: true,
        ..EntrySearch::default()
    };
    assert_eq!(found(&store, 1, &rules).len(), 1);
    let with_struck = EntrySearch {
        with_struck: true,
        limit: Some(50),
        ..EntrySearch::default()
    };
    let page = store
        .search_entries(&dockmaster(1), &dock, &with_struck)
        .expect("search");
    assert_eq!((page.entries.len(), page.more), (50, 1));
}

#[test]
fn a_note_that_is_sent_twice_is_written_once() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let keyed = WriteEntry {
        key: Some("k".into()),
        ..note("once", false)
    };
    let write = |dock| store.write_entry(&dockmaster(dock), &DockId::mint(dock), &keyed, 5);
    let first = write(1).expect("write");
    assert_eq!(write(1), Ok(first));
    assert_eq!(refused(write(2)), Conflict);
    assert_eq!(found(&store, 1, &EntrySearch::default()).len(), 1);
}
