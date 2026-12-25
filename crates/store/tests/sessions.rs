//! Posts on their way to agents: handed out until taken, answered once, whatever is sent twice.

mod common;

use boathouse_domain::RefusalKind::{Conflict, Forbidden};
use boathouse_domain::deliveries::Ending;
use boathouse_domain::tickets::{CloseReason, TicketNumber};
use boathouse_domain::{AgentId, BoatId, Caller, SessionId, TokenId};
use boathouse_protocol::*;
use boathouse_store::{Ended, NewToken, Store, StoreError, TokenKind};
use common::*;

fn start(store: &Store, session: u64, agent: &AgentId) -> Result<SessionId, StoreError> {
    let id = SessionId::mint(session);
    let secret = format!("session {session}");
    let token = NewToken {
        id: TokenId::mint(session),
        secret: &secret,
    };
    store.start_session(&id, agent, &token, 100).map(|()| id)
}

fn post(store: &Store, by: &Caller, conversation: i64, text: &str, to: &[AgentId]) -> i64 {
    let wanted = WritePost {
        text: text.into(),
        key: None,
        mentions: to.to_vec(),
    };
    store
        .write_post(by, conversation, &wanted, 200)
        .expect("post")
        .id
}

/// Hands out the next post under a mark of its own.
fn next(
    store: &Store,
    session: &SessionId,
    holding: &[&str],
    mark: &str,
) -> Option<(String, String)> {
    let holding: Vec<String> = holding.iter().map(|m| (*m).to_owned()).collect();
    store
        .next_post(session, &holding, mark)
        .expect("next")
        .map(|handed| (handed.mark, handed.text))
}

fn pair(mark: &str, text: &str) -> Option<(String, String)> {
    Some((mark.into(), text.into()))
}

fn end(store: &Store, session: &SessionId, mark: Option<&str>, words: Option<&str>) {
    ended(store, session, mark, Ending::Finished, words);
}

fn ended(
    store: &Store,
    session: &SessionId,
    started_by: Option<&str>,
    how: Ending,
    last_words: Option<&str>,
) {
    let ended = Ended {
        started_by,
        how,
        last_words,
    };
    store.end_turn(session, &ended, 400).expect("end the turn");
}

fn read(store: &Store, conversation: i64) -> Vec<Post> {
    store
        .posts(&Caller::Human, conversation, None, None)
        .expect("posts")
        .posts
}

/// The text of each post, with how far it got with its agents.
fn told(store: &Store, conversation: i64) -> Vec<(String, Vec<Progress>)> {
    read(store, conversation)
        .into_iter()
        .map(|p| (p.text, p.receipts.iter().map(|r| r.progress).collect()))
        .collect()
}

/// The person's line to an agent.
fn line(store: &Store, agent: &AgentId) -> i64 {
    let all = store
        .conversations(&Caller::Human, None, false)
        .expect("list");
    let of = |c: &Conversation| match &c.about {
        ConversationKind::Direct {
            agent: Person::Skipper { agent_id, .. } | Person::Dockmaster { agent_id, .. },
        } => agent_id == agent,
        _ => false,
    };
    all.iter().find(|c| of(c)).expect("a line").id
}

/// A ticket held by the skipper of boat 1, with its conversation.
fn held(store: &Store) -> (TicketNumber, i64) {
    let number = ready(store, "work");
    let ticket = moved(store, &skipper(1), number, TicketAction::Claim);
    (number, ticket.conversation_id)
}

#[test]
fn a_post_is_handed_out_until_it_is_taken_and_then_never_again() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let agent = AgentId::mint(1);
    let line = line(&store, &agent);
    let one = start(&store, 1, &agent).expect("start");
    assert_eq!(next(&store, &one, &[], "m0"), None);
    post(&store, &Caller::Human, line, "first", &[]);
    post(&store, &Caller::Human, line, "second", &[]);

    // Asking again gives the same post under the same mark, unless the session says that it holds it.
    assert_eq!(next(&store, &one, &[], "m1"), pair("m1", "first"));
    assert_eq!(next(&store, &one, &[], "m2"), pair("m1", "first"));
    assert_eq!(next(&store, &one, &["m1"], "m2"), pair("m2", "second"));
    assert_eq!(next(&store, &one, &["m1", "m2"], "m3"), None);
    assert_eq!(told(&store, line)[0].1, [Progress::Posted]);

    store.take(&one, "m1", 300).expect("take");
    store.take(&one, "m1", 999).expect("take it again");
    assert_eq!(told(&store, line)[0].1, [Progress::Taken { at: 300 }]);

    // The session dies. The next one gets what was not taken, still under its mark, and nothing else.
    store.end_session(&one, 310).expect("end");
    assert_eq!(refused(store.next_post(&one, &[], "m4")), Forbidden);
    let two = start(&store, 2, &agent).expect("start again");
    assert_eq!(next(&store, &two, &[], "m5"), pair("m2", "second"));
    store.take(&two, "m2", 320).expect("take");
    assert_eq!(next(&store, &two, &[], "m6"), None);
}

#[test]
fn the_last_words_of_a_turn_answer_the_post_that_started_it() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let agent = AgentId::mint(1);
    let (_, conversation) = held(&store);
    let session = start(&store, 1, &agent).expect("start");
    let asked = post(&store, &dockmaster(1), conversation, "How far?", &[]);
    let joined = post(&store, &Caller::Human, conversation, "And when?", &[]);
    for mark in ["m1", "m2"] {
        assert!(next(&store, &session, &[], mark).is_some());
        store.take(&session, mark, 300).expect("take");
    }
    end(&store, &session, Some("m1"), Some(" Half way. "));
    end(&store, &session, Some("m1"), Some(" Half way. "));

    let posts = read(&store, conversation);
    let answer = posts.last().expect("posts");
    assert_eq!(answer.text, "Half way.");
    assert!(matches!(&answer.author, Person::Skipper { agent_id, .. } if *agent_id == agent));
    // For the dockmaster, whose question it answers, and for nobody else.
    assert!(
        matches!(&answer.receipts[..], [Receipt { agent: Person::Dockmaster { agent_id, .. }, progress: Progress::Posted }]
            if *agent_id == dock_agent(1))
    );
    let by = answer.id;
    for id in [asked, joined] {
        let post = posts.iter().find(|p| p.id == id).expect("the post");
        let progress = Progress::Answered { at: 300, by };
        assert_eq!(post.receipts[0].progress, progress);
    }
    assert_eq!(posts.iter().filter(|p| p.text == "Half way.").count(), 1);
}

#[test]
fn an_agent_that_posted_itself_is_not_repeated() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let (number, conversation) = held(&store);
    let session = start(&store, 1, &AgentId::mint(1)).expect("start");
    // What it wrote before it took the post is no answer to it.
    post(&store, &skipper(1), conversation, "Starting.", &[]);
    post(&store, &Caller::Human, conversation, "Finish it", &[]);
    next(&store, &session, &[], "m1");
    store.take(&session, "m1", 300).expect("take");
    moved(&store, &skipper(1), number, TicketAction::Finish);
    end(&store, &session, Some("m1"), Some("I finished it."));
    let posts = read(&store, conversation);
    let last = posts.last().expect("posts");
    assert_eq!(last.text, "why", "the words it finished with");
    let asked = &posts[posts.len() - 2];
    let progress = Progress::Answered {
        at: 300,
        by: last.id,
    };
    assert_eq!(asked.receipts[0].progress, progress);
}

#[test]
fn a_turn_that_was_cut_off_answers_nothing() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let agent = AgentId::mint(1);
    let line = line(&store, &agent);
    let session = start(&store, 1, &agent).expect("start");
    post(&store, &Caller::Human, line, "long work", &[]);
    next(&store, &session, &[], "m1");
    store.take(&session, "m1", 300).expect("take");
    ended(
        &store,
        &session,
        Some("m1"),
        Ending::Stopped,
        Some("I was abou"),
    );
    // Nor does a turn that a person started at the terminal, or one whose mark a restored store does not know.
    end(&store, &session, None, Some("At the terminal."));
    end(&store, &session, Some("m9"), Some("To nobody."));
    store.take(&session, "m9", 300).expect("passed over");
    assert_eq!(
        told(&store, line),
        [("long work".into(), vec![Progress::Taken { at: 300 }])]
    );

    // The next post still lands.
    post(&store, &Caller::Human, line, "stop that", &[]);
    assert_eq!(next(&store, &session, &[], "m2"), pair("m2", "stop that"));
}

#[test]
fn a_post_is_for_the_holder_the_named_and_the_assigned() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let (number, conversation) = held(&store);
    let receipts = |id: i64| -> Vec<AgentId> {
        let posts = read(&store, conversation);
        let post = posts.into_iter().find(|p| p.id == id).expect("the post");
        let agent = |r: Receipt| match r.agent {
            Person::Skipper { agent_id, .. } | Person::Dockmaster { agent_id, .. } => agent_id,
            other => panic!("{other:?}"),
        };
        post.receipts.into_iter().map(agent).collect()
    };
    let [one, two] = [1, 2].map(AgentId::mint);
    let named = post(
        &store,
        &Caller::Human,
        conversation,
        "both",
        &[two.clone(), two.clone()],
    );
    assert_eq!(receipts(named), [one.clone(), two.clone()]);
    let own = post(&store, &skipper(1), conversation, "to myself", &[]);
    assert!(receipts(own).is_empty());

    // Somebody else takes the ticket away: the one who held it has to hear.
    let reason = CloseReason::Dropped;
    moved(
        &store,
        &Caller::Human,
        number,
        TicketAction::Close { reason },
    );
    let last = read(&store, conversation).last().expect("posts").id;
    assert_eq!(receipts(last), [one]);

    let number = ready(&store, "more");
    let to = AssignTicket {
        boat_id: BoatId::mint(2),
        text: Some("Yours.".into()),
        seen_holder: None,
        key: None,
    };
    let done = store.assign_ticket(&dockmaster(1), &repo(), number, &to, 50);
    let conversation = done.expect("assign").response.ticket.conversation_id;
    let post = read(&store, conversation).pop().expect("a post");
    assert_eq!(post.text, "Yours.");
    assert!(
        matches!(&post.receipts[0].agent, Person::Skipper { agent_id, .. } if *agent_id == two)
    );
}

#[test]
fn only_somebody_who_can_read_a_post_can_be_named_in_it() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let (_, ticket) = held(&store);
    let general = 1;
    let write = |conversation, agent: u64| {
        let wanted = WritePost {
            text: "hi".into(),
            key: None,
            mentions: vec![AgentId::mint(agent)],
        };
        store.write_post(&Caller::Human, conversation, &wanted, 50)
    };
    assert_eq!(
        refused(write(general, 1)),
        Forbidden,
        "a skipper in a channel"
    );
    assert_eq!(
        refused(write(ticket, 5)),
        Forbidden,
        "a skipper of another place"
    );
    write(ticket, 2).expect("one of this place");
    store.close_boat(&BoatId::mint(2), 60).expect("close");
    assert_eq!(refused(write(ticket, 2)), Forbidden, "its boat is closed");
}

#[test]
fn a_direct_line_is_between_the_person_and_one_agent() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let line = line(&store, &AgentId::mint(1));
    post(&store, &skipper(1), line, "hello", &[]);
    for other in [skipper(2), dockmaster(1)] {
        assert_eq!(refused(store.posts(&other, line, None, None)), Forbidden);
        let own = store.conversations(&other, None, false).expect("list");
        let lines = own
            .iter()
            .filter(|c| matches!(c.about, ConversationKind::Direct { .. }));
        assert_eq!(lines.count(), 1);
        assert!(own.iter().all(|c| c.id != line));
    }
    // Once the boat is closed the line stays while something in it is unread.
    let listed = || {
        let all = store
            .conversations(&Caller::Human, None, false)
            .expect("list");
        all.iter().any(|c| c.id == line)
    };
    store.close_boat(&BoatId::mint(1), 60).expect("close");
    assert!(listed());
    let last = read(&store, line)[0].id;
    store
        .mark_read(&Caller::Human, line, last, 70)
        .expect("read");
    assert!(!listed());
    let late = WritePost {
        text: "too late".into(),
        key: None,
        mentions: vec![],
    };
    assert_eq!(
        refused(store.write_post(&Caller::Human, line, &late, 80)),
        Forbidden
    );
}

#[test]
fn an_agent_runs_once_at_a_time_and_its_credential_ends_with_the_run() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let agent = AgentId::mint(1);
    let kind = |secret: &str| {
        let found = store.identify(secret, 500).expect("look up");
        found.map(|credential| (credential.kind, credential.caller))
    };
    assert_eq!(store.last_reference(&agent), Ok(None));
    let one = start(&store, 1, &agent).expect("start");
    assert_eq!(refused(start(&store, 2, &agent)), Conflict);
    let own = Some((TokenKind::Session(one.clone()), skipper(1)));
    assert_eq!(kind("session 1"), own);
    store.open_session(&one, "talk-1", 110).expect("open");
    store.open_session(&one, "talk-2", 120).expect("moved on");
    store.end_session(&one, 130).expect("end");
    store.end_session(&one, 140).expect("end it again");
    assert_eq!(kind("session 1"), None);

    let two = start(&store, 2, &agent).expect("start again");
    assert_eq!(store.last_reference(&agent), Ok(Some("talk-2".into())));
    assert_eq!(
        kind("session 2"),
        Some((TokenKind::Session(two), skipper(1)))
    );
    store.close_boat(&BoatId::mint(1), 150).expect("close");
    assert_eq!(kind("session 2"), None);
    assert_eq!(refused(start(&store, 3, &agent)), Forbidden);
}

#[test]
fn a_dockmaster_hears_what_its_skippers_leave_for_it_to_decide() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let heard = |number: TicketNumber| -> Vec<bool> {
        let line = store.ticket(&Caller::Human, &repo(), number).expect("it");
        let posts = read(&store, line.ticket.conversation_id);
        let over = |r: &Receipt| matches!(&r.agent, Person::Dockmaster { agent_id, .. } if *agent_id == dock_agent(1));
        let is_heard = |post: &Post| post.receipts.iter().any(over);
        posts.iter().map(is_heard).collect()
    };
    let filed = store.file_ticket(&skipper(1), &wanted("found it"), 0, 10);
    let number = filed.expect("file").number;
    assert_eq!(heard(number), [true]);
    let boss = &dockmaster(1);
    moved(&store, boss, number, TicketAction::Promote { rank: None });
    let own = &skipper(1);
    for action in [
        TicketAction::Claim,
        TicketAction::Block,
        TicketAction::Claim,
        TicketAction::Release { rank: None },
        TicketAction::Claim,
        TicketAction::Finish,
    ] {
        moved(&store, own, number, action);
    }
    let all = [true, false, false, true, false, true, false, true];
    assert_eq!(heard(number), all);
}

#[test]
fn an_assignment_that_is_sent_twice_tells_the_skipper_once() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let number = ready(&store, "t");
    let to = AssignTicket {
        boat_id: BoatId::mint(1),
        text: Some("Yours.".into()),
        seen_holder: None,
        key: Some("k".into()),
    };
    let assign = |by: &Caller| store.assign_ticket(by, &repo(), number, &to, 50);
    let first = assign(&dockmaster(1)).expect("assign").response;
    let again = assign(&dockmaster(1)).expect("again").response;
    assert_eq!(first, again);
    let said = read(&store, first.ticket.conversation_id);
    assert_eq!(said.iter().filter(|p| p.text == "Yours.").count(), 1);
    assert_eq!(refused(assign(&Caller::Human)), Conflict);
}

#[test]
fn a_dockmaster_hears_what_its_skipper_answers() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let (number, conversation) = held(&store);
    let session = start(&store, 1, &AgentId::mint(1)).expect("start");
    let heard = |text: &str| {
        let posts = read(&store, conversation);
        let post = posts.iter().find(|p| p.text == text).expect("the post");
        let mut agents = post.receipts.iter().map(|r| match &r.agent {
            Person::Dockmaster { agent_id, .. } => agent_id.clone(),
            other => panic!("{other:?}"),
        });
        (agents.next(), agents.next())
    };
    let own = (Some(dock_agent(1)), None);
    let turn = |by: &Caller, mark: &str, during: &dyn Fn(), words: &str| {
        post(&store, by, conversation, mark, &[AgentId::mint(1)]);
        next(&store, &session, &[], mark);
        store.take(&session, mark, 300).expect("take");
        during();
        end(&store, &session, Some(mark), Some(words));
    };

    turn(&dockmaster(1), "merge it", &|| (), "It is merged.");
    assert_eq!(heard("It is merged."), own);
    // The report comes again when its answer was lost.
    end(&store, &session, Some("merge it"), Some("It is merged."));
    assert_eq!(heard("It is merged."), own);
    let write = || {
        post(&store, &skipper(1), conversation, "On main.", &[]);
    };
    turn(&dockmaster(1), "where?", &write, "I said where.");
    assert_eq!(heard("On main."), own);
    let name = || {
        let to = [dock_agent(1)];
        post(&store, &skipper(1), conversation, "Look here.", &to);
    };
    turn(&dockmaster(1), "what now?", &name, "Named you.");
    assert_eq!(heard("Look here."), own);

    // Nobody else's question is the dockmaster's, and neither is one of another dock.
    turn(&Caller::Human, "and you?", &|| (), "Fine.");
    assert_eq!(heard("Fine."), (None, None));
    // What it did to a ticket says it already, or will when it is done.
    let finish = || drop(moved(&store, &skipper(1), number, TicketAction::Finish));
    turn(&dockmaster(1), "finish it", &finish, "Finished.");
    let after = read(&store, conversation);
    assert_eq!(after.last().expect("posts").text, "why");
    assert_eq!(heard("why").1, None);

    // The dockmaster's own last words still wake nobody, so the two never go on by themselves.
    let other = start(&store, 2, &dock_agent(1)).expect("start");
    next(&store, &other, &[], "d1");
    store.take(&other, "d1", 400).expect("take");
    end(&store, &other, Some("d1"), Some("Good."));
    assert_eq!(heard("Good."), (None, None));
}
