//! Worksites, the change feed and who an agent is.

mod common;

use common::{Folder, key};
use hopper_domain::{AgentId, Caller, FloorId, JobId, RefusalKind};
use hopper_protocol::{AddWorksite, ChangeBody};
use hopper_store::StoreError;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

fn wanted(raw: &str) -> AddWorksite {
    AddWorksite {
        key: key(raw),
        label: None,
    }
}

#[test]
fn a_worksite_is_added_once_and_outlives_the_process() {
    let folder = Folder::new();
    let store = folder.open();
    let worksite = store
        .add_worksite(&Caller::Human, &wanted("/work/repo"), 10)
        .expect("add");
    assert_eq!(worksite.label, "repo");
    let again = store.add_worksite(&Caller::Human, &wanted("/work/repo"), 99);
    assert_eq!(again.as_ref(), Ok(&worksite));
    drop(store);
    assert_eq!(folder.open().worksites(), Ok(vec![worksite]));
}

#[test]
fn the_feed_answers_from_a_cursor_and_says_when_it_cannot() {
    let folder = Folder::new();
    let store = folder.open();
    let start = store.changes_after(None).expect("start").cursor;
    let told = Arc::new(AtomicU32::new(0));
    let count = Arc::clone(&told);
    store.on_change(move || {
        count.fetch_add(1, Ordering::Relaxed);
    });
    for (at, raw) in [(10, "/work/a"), (20, "/work/b"), (20, "/work/b")] {
        store
            .add_worksite(&Caller::Human, &wanted(raw), at)
            .expect("add");
    }
    assert_eq!(told.load(Ordering::Relaxed), 2, "once for each change");

    let feed = store.changes_after(Some(start)).expect("read");
    let worksites: Vec<_> = feed.changes.iter().map(|c| c.worksite.clone()).collect();
    assert_eq!(worksites, [key("/work/a"), key("/work/b")]);
    assert_eq!(feed.changes[0].body, ChangeBody::WorksiteAdded);
    let next = store.changes_after(Some(feed.cursor)).expect("read");
    assert_eq!((next.changes.len(), next.resync), (0, false));

    let ahead = store.changes_after(Some(feed.cursor + 1)).expect("read");
    assert!(ahead.resync);
    store.prune_changes(20).expect("prune");
    assert!(store.changes_after(Some(start)).expect("read").resync);
    let rest = store.changes_after(Some(feed.cursor - 1)).expect("read");
    assert_eq!((rest.changes.len(), rest.resync), (1, false));
}

#[test]
fn an_agent_is_who_the_records_say_until_its_job_closes() {
    let folder = Folder::new();
    let store = folder.open();
    store
        .add_worksite(&Caller::Human, &wanted("/work/repo"), 1)
        .expect("add");
    let (floor, job) = (FloorId::mint(1), JobId::mint(1));
    let (lead, operator) = (AgentId::mint(1), AgentId::mint(2));
    store
        .record_floor(&floor, &key("/work/repo"), &lead, 2)
        .expect("floor");
    store
        .record_job(&job, &floor, "kestrel", &operator, 3)
        .expect("job");
    let expected = Caller::Foreman {
        agent: lead.clone(),
        floor: floor.clone(),
    };
    assert_eq!(store.caller_for_agent(&lead), Ok(expected));
    let caller = store.caller_for_agent(&operator).expect("an open job");
    assert_eq!(caller.job(), Some(&job));
    assert!(matches!(
        store.add_worksite(&caller, &wanted("/work/other"), 4),
        Err(StoreError::Refused(r)) if r.kind == RefusalKind::Forbidden
    ));
    store
        .close_agent(&Caller::Human, &operator, None, 5)
        .expect("close");
    assert!(store.caller_for_agent(&operator).is_err());
    assert!(store.caller_for_agent(&lead).is_ok());
}
