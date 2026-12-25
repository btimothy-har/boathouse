//! The life of an agent, from opening to closing, with what it leaves behind.

mod common;

use boathouse_domain::RefusalKind::{Conflict, Forbidden, Invalid, NotFound};
use boathouse_domain::tickets::TicketState;
use boathouse_domain::{AgentId, BoatId, Caller::Human, DockId, SessionId, TokenId};
use boathouse_protocol::*;
use boathouse_store::{AgentRecord, CopyRecord, NewToken, Run, Store, StoreError};
use common::*;

fn dock(store: &Store, n: u64) -> Result<(AgentRecord, bool), StoreError> {
    store.open_dock(&Human, &repo(), (&DockId::mint(n), &dock_agent(n)), 10)
}

fn boat(store: &Store, n: u64, name: &str) -> Result<AgentRecord, StoreError> {
    let ids = (&BoatId::mint(n), &AgentId::mint(n));
    store.open_boat(&Human, &repo(), name, ids, 20)
}

/// A store with the place and nobody in it.
fn place(folder: &Folder) -> Store {
    let store = folder.open();
    let wanted = AddPlace {
        key: repo(),
        label: None,
    };
    store.add_place(&Human, &wanted, 1).expect("place");
    store
}

fn start(store: &Store, session: u64, agent: &AgentId) -> SessionId {
    let id = SessionId::mint(session);
    let token = NewToken {
        id: TokenId::mint(session),
        secret: &format!("session {session}"),
    };
    store
        .start_session(&id, agent, "one", &token, 30)
        .expect("start");
    id
}

fn agent(store: &Store, n: u64) -> AgentRecord {
    store.agent(&AgentId::mint(n)).expect("the agent")
}

/// How often an agent was announced while `work` ran.
fn announced(store: &Store, agent: &AgentId, work: impl FnOnce()) -> usize {
    let before = store.changes_after(None).expect("feed").cursor;
    work();
    let after = store.changes_after(Some(before)).expect("feed").changes;
    let body = ChangeBody::AgentChanged {
        agent_id: agent.clone(),
    };
    after.iter().filter(|c| c.body == body).count()
}

#[test]
fn a_place_has_one_open_dock_and_its_boats_have_names_of_their_own() {
    let folder = Folder::new();
    let store = place(&folder);
    assert_eq!(refused(boat(&store, 1, "kestrel")), Conflict, "no dock yet");
    let nowhere = store.open_dock(&Human, &other(), (&DockId::mint(9), &dock_agent(9)), 10);
    assert_eq!(refused(nowhere), NotFound);

    let (first, new) = dock(&store, 1).expect("open");
    assert!(new && first.run == Run::Preparing);
    let (again, new) = dock(&store, 2).expect("open again");
    assert!(!new);
    assert_eq!(again, first);

    let one = boat(&store, 1, " kestrel ").expect("a boat");
    assert!(matches!(&one.person, Person::Skipper { boat, .. } if boat.name == "kestrel"));
    assert_eq!(refused(boat(&store, 2, "Kestrel")), Conflict);
    assert_eq!(refused(boat(&store, 2, "")), Invalid);
    boat(&store, 2, "avocet").expect("another");
    let listed = store.agents(Some(&repo()), false).expect("list");
    let ids: Vec<_> = listed.into_iter().map(|a| a.id).collect();
    assert_eq!(ids, [dock_agent(1), AgentId::mint(2), AgentId::mint(1)]);
    assert_eq!(store.agents(Some(&other()), true), Ok(vec![]));

    // A dockmaster runs the boats of its own dock, and nobody's dock.
    let own = dockmaster(1);
    let ids = (&BoatId::mint(3), &AgentId::mint(3));
    let opened = store.open_boat(&own, &repo(), "heron", ids, 20);
    let heron = opened.expect("open").id;
    store.run_again(&own, &heron, 21).expect("restart");
    store.check_may_close(&own, &heron).expect("may close");
    store.close_agent(&own, &heron, None, 22).expect("close");
    let whole = store.run_again(&own, &dock_agent(1), 23);
    assert_eq!(refused(whole), Forbidden);
    let named = |name| store.agent_named(&repo(), name);
    assert_eq!(named("KESTREL").expect("a boat").id, AgentId::mint(1));
    assert_eq!(named("dockmaster").expect("it").id, dock_agent(1));
    assert_eq!(refused(named("heron")), NotFound, "it is closed");

    for caller in [dockmaster(2), skipper(1)] {
        let ids = (&BoatId::mint(7), &AgentId::mint(7));
        let opened = store.open_boat(&caller, &repo(), "own", ids, 20);
        assert_eq!(refused(opened), Forbidden);
        assert_eq!(
            refused(store.run_again(&caller, &AgentId::mint(1), 20)),
            Forbidden
        );
        // Asked before the machine takes anything down, so it has to refuse as well.
        let may = store.check_may_close(&caller, &AgentId::mint(1));
        assert_eq!(refused(may), Forbidden);
        let closed = store.close_agent(&caller, &AgentId::mint(1), None, 20);
        assert_eq!(refused(closed), Forbidden);
    }
}

#[test]
fn an_agent_runs_ends_and_runs_again_with_its_copy_and_its_tickets() {
    let folder = Folder::new();
    let store = place(&folder);
    dock(&store, 1).expect("dock");
    boat(&store, 1, "kestrel").expect("boat");
    let id = AgentId::mint(1);
    let copy = CopyRecord {
        path: "/copies/kestrel".into(),
        branch: "boat/kestrel".into(),
        base: "refs/remotes/origin/main".into(),
        subfolder: Some("web".into()),
    };
    let times = announced(&store, &id, || {
        store.keep_copy(&BoatId::mint(1), &copy, 25).expect("keep");
    });
    assert_eq!(times, 1);

    let session = start(&store, 1, &id);
    let running = |opened| Run::Running {
        session: session.clone(),
        started_at: 30,
        opened,
    };
    assert_eq!(agent(&store, 1).run, running(false));
    // It says which conversation it is in more than once, and only the first time makes it another state.
    let times = announced(&store, &id, || {
        store.open_session(&session, "talk", 31).expect("open");
        store.open_session(&session, "talk", 32).expect("open");
    });
    assert_eq!(times, 1);
    assert_eq!(agent(&store, 1).run, running(true));

    let number = ready(&store, "work");
    moved(&store, &skipper(1), number, TicketAction::Claim);
    store.agent_ended(&id, "it crashed", 40).expect("end");
    let ended = agent(&store, 1);
    let why = Run::Ended {
        why: "it crashed".into(),
        at: 40,
    };
    assert_eq!((&ended.run, &ended.copy), (&why, &Some(copy.clone())));
    assert_eq!(ended.holds.len(), 1, "it stopped with open work");
    assert_eq!(store.identify("session 1", 41), Ok(None));

    let again = store.run_again(&Human, &id, 50).expect("again");
    assert_eq!((again.run, again.copy), (Run::Preparing, Some(copy)));
    start(&store, 2, &id);
    let last = store.last_talk(&id).expect("look");
    assert_eq!(last.expect("a talk").reference, "talk");
    // Running again while it runs ends the old run first.
    let again = store.run_again(&Human, &id, 60).expect("again");
    assert_eq!(again.run, Run::Preparing);
    assert_eq!(store.identify("session 2", 61), Ok(None));
}

#[test]
fn closing_gives_back_what_a_boat_had_and_a_dock_goes_last() {
    let folder = Folder::new();
    let store = place(&folder);
    dock(&store, 1).expect("dock");
    boat(&store, 1, "kestrel").expect("boat");
    let (lead, id) = (dock_agent(1), AgentId::mint(1));
    let (held, assigned) = (ready(&store, "held"), ready(&store, "assigned"));
    let to = AssignTicket {
        boat_id: BoatId::mint(1),
        text: None,
        seen_holder: None,
        key: None,
    };
    for number in [held, assigned] {
        store
            .assign_ticket(&Human, &repo(), number, &to, 25)
            .expect("assign");
    }
    start(&store, 1, &id);
    moved(&store, &skipper(1), held, TicketAction::Claim);

    assert_eq!(refused(store.check_may_close(&Human, &lead)), Conflict);
    assert_eq!(
        refused(store.close_agent(&Human, &lead, None, 40)),
        Conflict
    );
    assert_eq!(store.check_may_close(&Human, &id), Ok(()));
    let closed = store
        .close_agent(&Human, &id, Some("the copy is gone"), 40)
        .expect("close");
    let run = Run::Closed {
        note: Some("the copy is gone".into()),
        at: 40,
    };
    assert_eq!((&closed.run, closed.holds.len()), (&run, 0));
    assert_eq!(store.identify("session 1", 41), Ok(None));
    for number in [held, assigned] {
        let ticket = store.ticket(&Human, &repo(), number).expect("read").ticket;
        assert_eq!(
            (ticket.state, ticket.assigned_to),
            (TicketState::Ready, None)
        );
    }

    // Closed is the end of it, whatever arrives late.
    let times = announced(&store, &id, || {
        store.agent_ended(&id, "late news", 50).expect("late");
    });
    assert_eq!(times, 0);
    let again = store.close_agent(&Human, &id, Some("twice"), 50);
    assert_eq!(again.expect("again").run, run);
    assert_eq!(refused(store.run_again(&Human, &id, 50)), Conflict);
    let open = |closed| store.agents(None, closed).expect("list").len();
    assert_eq!((open(false), open(true)), (1, 2));

    store
        .close_agent(&Human, &lead, None, 60)
        .expect("the dock");
    assert_eq!(open(false), 0);
    let (next, new) = dock(&store, 2).expect("a new dock");
    assert!(new && next.id == dock_agent(2));
    boat(&store, 2, "kestrel").expect("the name is free again");
}
