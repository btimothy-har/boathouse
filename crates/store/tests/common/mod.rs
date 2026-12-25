//! A store in a folder of its own, with two docks in one place and a third in another.

#![allow(dead_code)]

use boathouse_domain::plans::{NewStep, StepKind};
use boathouse_domain::tickets::TicketNumber;
use boathouse_domain::{AgentId, BoatId, Caller, DockId, PlaceKey, RefusalKind};
use boathouse_protocol::{ActOnTicket, AddPlace, FileTicket, Plan, Ticket, TicketAction};
use boathouse_store::{Store, StoreError};
use std::fmt::Debug;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("boathouse-store-{}-{n}", std::process::id()));
        std::fs::create_dir(&path).expect("make a folder");
        Self(path)
    }

    pub fn db(&self) -> PathBuf {
        self.0.join("boathouse.db")
    }

    pub fn open(&self) -> Store {
        Store::open(&self.db()).expect("open")
    }

    /// Reads or changes the file behind the store's back.
    pub fn raw(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(self.db()).expect("open")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn key(raw: &str) -> PlaceKey {
    PlaceKey::parse(raw).expect("a place")
}

pub fn repo() -> PlaceKey {
    key("/work/repo")
}

pub fn other() -> PlaceKey {
    key("/work/other")
}

pub fn dock_agent(dock: u64) -> AgentId {
    AgentId::mint(0xd0 + dock)
}

pub fn dockmaster(dock: u64) -> Caller {
    Caller::Dockmaster {
        agent: dock_agent(dock),
        dock: DockId::mint(dock),
    }
}

fn dock_of(boat: u64) -> u64 {
    boat.div_ceil(2)
}

/// Boats 1 and 2 belong to dock 1, 3 and 4 to dock 2, and 5 and 6 to dock 3, which works in the other place.
pub fn skipper(n: u64) -> Caller {
    Caller::Skipper {
        agent: AgentId::mint(n),
        boat: BoatId::mint(n),
        dock: DockId::mint(dock_of(n)),
        place: if dock_of(n) == 3 { other() } else { repo() },
    }
}

pub fn crew(store: &Store) {
    for place in [repo(), other()] {
        let wanted = AddPlace {
            key: place,
            label: None,
        };
        store.add_place(&Caller::Human, &wanted, 1).expect("place");
    }
    for dock in 1..=3 {
        let place = if dock == 3 { other() } else { repo() };
        store
            .record_dock(&DockId::mint(dock), &place, &dock_agent(dock), 1)
            .expect("dock");
    }
    for boat in 1..=6 {
        store
            .record_boat(
                &BoatId::mint(boat),
                &DockId::mint(dock_of(boat)),
                &format!("boat-{boat}"),
                &AgentId::mint(boat),
                1,
            )
            .expect("boat");
    }
}

pub fn wanted(title: &str) -> FileTicket {
    FileTicket {
        place: repo(),
        title: title.into(),
        body: "Do it.".into(),
        parent: None,
        waits_for: vec![],
        labels: vec![],
        key: None,
    }
}

pub fn file(store: &Store, title: &str) -> TicketNumber {
    store
        .file_ticket(&Caller::Human, &wanted(title), 0, 10)
        .expect("file")
        .number
}

pub fn act(action: TicketAction, text: &str) -> ActOnTicket {
    ActOnTicket {
        action,
        text: text.into(),
        branch: None,
        pull: None,
    }
}

pub fn moved(store: &Store, caller: &Caller, number: TicketNumber, action: TicketAction) -> Ticket {
    store
        .act_on_ticket(caller, &repo(), number, &act(action, "why"), 20)
        .unwrap_or_else(|e| panic!("{number} {action:?}: {e}"))
}

pub fn ready(store: &Store, title: &str) -> TicketNumber {
    let number = file(store, title);
    // Last in the queue, so that the order of the calls is the order of the queue.
    moved(
        store,
        &Caller::Human,
        number,
        TicketAction::Promote { rank: Some(99) },
    );
    number
}

/// The numbers and ranks of the queue, in order.
pub fn queue(store: &Store) -> Vec<(u32, u32)> {
    let filter = boathouse_store::TicketFilter {
        place: Some(repo()),
        states: vec![boathouse_domain::tickets::TicketState::Ready],
        ..Default::default()
    };
    let tickets = store
        .tickets(&Caller::Human, &filter)
        .expect("list")
        .tickets;
    tickets
        .iter()
        .map(|t| (t.number.0, t.rank.expect("ready")))
        .collect()
}

pub fn refused<T: Debug>(result: Result<T, StoreError>) -> RefusalKind {
    match result {
        Err(StoreError::Refused(refusal)) => refusal.kind,
        other => panic!("this should be refused: {other:?}"),
    }
}

/// A plan of boat `n`, filed with the files as they are in the tree `start`.
pub fn file_plan(
    store: &Store,
    n: u64,
    tickets: &[TicketNumber],
    kinds: &[StepKind],
    now: i64,
) -> Result<Plan, StoreError> {
    let steps: Vec<NewStep> = kinds
        .iter()
        .map(|kind| NewStep {
            kind: *kind,
            goal: format!("a {kind}"),
            criteria: vec!["it holds".into()],
        })
        .collect();
    let wanted = (&["a goal".to_owned()][..], tickets, &steps[..]);
    store.file_plan(&skipper(n), wanted, ("start", "base"), now)
}
