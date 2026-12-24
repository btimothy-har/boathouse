//! The parts of the store that exist so far, through its public surface.

use boathouse_domain::{AgentId, BoatId, Caller, DockId, PlaceKey, RefusalKind};
use boathouse_protocol::{AddPlace, ChangeBody};
use boathouse_store::{Store, StoreError};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("boathouse-store-{}-{n}", std::process::id()));
        std::fs::create_dir(&path).expect("make a folder");
        Self(path)
    }

    fn open(&self) -> Store {
        Store::open(&self.0.join("boathouse.db")).expect("open")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn key(raw: &str) -> PlaceKey {
    PlaceKey::parse(raw).expect("a place")
}

fn wanted(raw: &str) -> AddPlace {
    AddPlace {
        key: key(raw),
        label: None,
    }
}

#[test]
fn a_place_is_added_once_and_outlives_the_process() {
    let folder = Folder::new();
    let store = folder.open();
    let place = store
        .add_place(&Caller::Human, &wanted("/work/repo"), 10)
        .expect("add");
    assert_eq!((place.label.as_str(), place.open_tickets), ("repo", 0));
    let again = store.add_place(&Caller::Human, &wanted("/work/repo"), 99);
    assert_eq!(again.as_ref(), Ok(&place));
    drop(store);
    assert_eq!(folder.open().places(), Ok(vec![place]));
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
            .add_place(&Caller::Human, &wanted(raw), at)
            .expect("add");
    }
    assert_eq!(told.load(Ordering::Relaxed), 2, "once for each change");

    let feed = store.changes_after(Some(start)).expect("read");
    let places: Vec<_> = feed.changes.iter().map(|c| c.place.clone()).collect();
    assert_eq!(places, [key("/work/a"), key("/work/b")]);
    assert_eq!(feed.changes[0].body, ChangeBody::PlaceAdded);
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
fn an_agent_is_who_the_records_say_until_its_boat_closes() {
    let folder = Folder::new();
    let store = folder.open();
    store
        .add_place(&Caller::Human, &wanted("/work/repo"), 1)
        .expect("add");
    let (dock, boat) = (DockId::mint(1), BoatId::mint(1));
    let (lead, skipper) = (AgentId::mint(1), AgentId::mint(2));
    store
        .record_dock(&dock, &key("/work/repo"), &lead, 2)
        .expect("dock");
    store
        .record_boat(&boat, &dock, "kestrel", &skipper, 3)
        .expect("boat");
    let expected = Caller::Dockmaster {
        agent: lead.clone(),
        dock: dock.clone(),
    };
    assert_eq!(store.caller_for_agent(&lead), Ok(expected));
    let caller = store.caller_for_agent(&skipper).expect("an open boat");
    assert_eq!(caller.boat(), Some(&boat));
    assert!(matches!(
        store.add_place(&caller, &wanted("/work/other"), 4),
        Err(StoreError::Refused(r)) if r.kind == RefusalKind::Forbidden
    ));
    store.close_boat(&boat, 5).expect("close");
    assert!(store.caller_for_agent(&skipper).is_err());
    assert!(store.caller_for_agent(&lead).is_ok());
}
