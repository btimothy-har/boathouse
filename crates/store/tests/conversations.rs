//! Channels, posts and read marks.

mod common;

use boathouse_domain::AgentId;
use boathouse_domain::Caller::{self, Human};
use boathouse_domain::RefusalKind::{Conflict, Forbidden, Invalid, NotFound};
use boathouse_domain::tickets::CloseReason;
use boathouse_protocol::*;
use boathouse_store::Store;
use common::*;

fn say(text: &str, key: Option<&str>) -> WritePost {
    WritePost {
        text: text.into(),
        key: key.map(str::to_owned),
        mentions: vec![],
    }
}

fn channel(name: &str) -> OpenChannel {
    OpenChannel {
        place: repo(),
        name: name.into(),
    }
}

fn general(store: &Store) -> Conversation {
    store
        .conversations(&Human, Some(&repo()), false)
        .expect("list")
        .remove(0)
}

fn names(store: &Store, archived: bool) -> Vec<String> {
    let found = store
        .conversations(&Human, Some(&repo()), archived)
        .expect("list");
    found
        .into_iter()
        .filter_map(|c| match c.about {
            ConversationKind::Channel { name, .. } => Some(name),
            ConversationKind::Ticket { number, .. } => Some(number.to_string()),
            // Every agent has one, and `sessions.rs` tests them.
            ConversationKind::Direct { .. } => None,
        })
        .collect()
}

#[test]
fn a_post_sent_twice_is_written_once() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let id = general(&store).id;
    let first = store
        .write_post(&Human, id, &say(" hello ", Some("k")), 5)
        .expect("post");
    assert_eq!((first.text.as_str(), first.at), ("hello", 5));
    assert_eq!(
        store.write_post(&Human, id, &say("hello", Some("k")), 9),
        Ok(first.clone())
    );
    let page = store.posts(&Human, id, None, None).expect("read");
    assert_eq!(page.posts, [first]);
    assert_eq!(
        refused(store.write_post(&dockmaster(1), id, &say("x", Some("k")), 9)),
        Conflict
    );
    let release = store
        .open_channel(&Human, &channel("release"), 6)
        .expect("open");
    assert_eq!(
        refused(store.write_post(&Human, release.id, &say("x", Some("k")), 9)),
        Conflict
    );
}

#[test]
fn pages_go_back_to_the_first_post() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let id = general(&store).id;
    for n in 1..=7 {
        store
            .write_post(&Human, id, &say(&n.to_string(), None), n)
            .expect("post");
    }
    let mut before = None;
    let mut seen = Vec::new();
    for (texts, older) in [("567", true), ("234", true), ("1", false)] {
        let page = store.posts(&Human, id, before, Some(3)).expect("read");
        let found: String = page.posts.iter().map(|p| p.text.as_str()).collect();
        assert_eq!((found.as_str(), page.older), (texts, older));
        before = Some(page.posts[0].id);
        seen.push(found);
    }
    assert_eq!(
        store
            .posts(&Human, id, None, Some(7))
            .expect("read")
            .posts
            .len(),
        7
    );
}

#[test]
fn read_marks_only_move_forward_and_only_to_what_is_there() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let id = general(&store).id;
    let posts: Vec<i64> = ["a", "b"]
        .iter()
        .map(|t| {
            store
                .write_post(&dockmaster(1), id, &say(t, None), 5)
                .expect("post")
                .id
        })
        .collect();
    store
        .write_post(&Human, id, &say("mine", None), 6)
        .expect("post");
    let elsewhere = file(&store, "makes an id in another conversation");
    assert!(elsewhere.0 > 0);
    assert_eq!(general(&store).unread, 2);
    assert_eq!(store.places().expect("places")[1].unread, 2);

    store.mark_read(&Human, id, posts[0], 7).expect("mark");
    assert_eq!(
        (general(&store).unread, general(&store).read_through),
        (1, posts[0])
    );
    store.mark_read(&Human, id, i64::MAX, 7).expect("mark");
    assert_eq!(
        general(&store).read_through,
        posts[1] + 1,
        "the newest post here"
    );
    let cursor = store.changes_after(None).expect("start").cursor;
    store.mark_read(&Human, id, posts[0], 8).expect("mark");
    assert_eq!(general(&store).unread, 0);
    assert_eq!(store.changes_after(None).expect("start").cursor, cursor);
    assert_eq!(
        refused(store.mark_read(&dockmaster(1), id, 1, 9)),
        Forbidden
    );
}

#[test]
fn channels_open_archive_and_come_back() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let refused_to = |by: &Caller| {
        assert_eq!(
            refused(store.open_channel(by, &channel("release"), 5)),
            Forbidden
        );
        let id = general(&store).id;
        assert_eq!(refused(store.archive_channel(by, id, false, 5)), Forbidden);
    };
    refused_to(&dockmaster(1));
    refused_to(&skipper(1));
    let release = store
        .open_channel(&Human, &channel("#Release"), 5)
        .expect("open");
    assert_eq!(
        store.open_channel(&Human, &channel("release"), 6),
        Ok(release.clone())
    );
    assert_eq!(names(&store, false), ["general", "release"]);
    store
        .archive_channel(&Human, release.id, true, 7)
        .expect("archive");
    assert_eq!(names(&store, false), ["general"]);
    assert_eq!(names(&store, true), ["general", "release"]);
    assert_eq!(
        refused(store.write_post(&Human, release.id, &say("x", None), 8)),
        Conflict
    );
    assert_eq!(
        refused(store.open_channel(&Human, &channel("release"), 8)),
        Conflict
    );
    store
        .archive_channel(&Human, release.id, false, 9)
        .expect("back");
    store
        .write_post(&Human, release.id, &say("x", None), 10)
        .expect("post");
    assert_eq!(
        refused(store.archive_channel(&Human, general(&store).id, true, 11)),
        Conflict
    );
    let ticket = file(&store, "t");
    let ticket = store.ticket(&Human, &repo(), ticket).expect("get").ticket;
    assert_eq!(
        refused(store.archive_channel(&Human, ticket.conversation_id, true, 11)),
        NotFound
    );
}

#[test]
fn a_skipper_sees_and_uses_its_own_line_and_its_places_tickets_only() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let number = file(&store, "t");
    let id = store
        .ticket(&Human, &repo(), number)
        .expect("get")
        .ticket
        .conversation_id;
    let seen = store.conversations(&skipper(1), None, false).expect("list");
    let [line, ticket] = seen.as_slice() else {
        panic!("{seen:?}");
    };
    assert_eq!(ticket.id, id);
    let own = AgentId::mint(1);
    assert!(matches!(
        &line.about,
        ConversationKind::Direct { agent: Person::Skipper { agent_id, .. } } if *agent_id == own
    ));
    store
        .write_post(&skipper(1), id, &say("on it", None), 5)
        .expect("post");
    for (caller, conversation) in [(skipper(1), general(&store).id), (skipper(5), id)] {
        assert_eq!(
            refused(store.posts(&caller, conversation, None, None)),
            Forbidden
        );
        assert_eq!(
            refused(store.write_post(&caller, conversation, &say("x", None), 6)),
            Forbidden
        );
    }
    assert_eq!(refused(store.posts(&Human, 999, None, None)), NotFound);
}

#[test]
fn a_closed_ticket_stays_listed_while_something_is_unread() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let number = file(&store, "t");
    let close = TicketAction::Close {
        reason: CloseReason::Dropped,
    };
    let ticket = moved(&store, &dockmaster(1), number, close);
    assert_eq!(names(&store, false), ["general", "#1"]);
    store
        .mark_read(&Human, ticket.conversation_id, i64::MAX, 9)
        .expect("mark");
    assert_eq!(names(&store, false), ["general"]);
}

#[test]
fn an_ask_is_open_until_the_person_says_something_there() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let line = |number| {
        let found = store.ticket(&Human, &repo(), number).expect("get");
        found.ticket.conversation_id
    };
    let ticket = ready(&store, "t");
    let (here, elsewhere) = (line(ticket), line(file(&store, "u")));
    moved(&store, &skipper(1), ticket, TicketAction::Claim);
    let ask =
        |caller: &Caller, id| store.ask(caller, id, &say("Which?", Some(&format!("k{id}"))), 5);
    assert_eq!(refused(ask(&Human, here)), Forbidden);
    let first = ask(&dockmaster(1), here).expect("ask");
    assert_eq!(ask(&dockmaster(1), here).expect("again").id, first.id);
    let other = ask(&dockmaster(1), elsewhere).expect("ask");
    let open = || -> Vec<i64> {
        let found = store.open_asks().expect("list");
        found.iter().map(|ask| ask.post.id).collect()
    };
    assert_eq!(open(), [first.id, other.id]);
    assert_eq!(store.open_asks().expect("list")[0].conversation.id, here);

    // Another agent's opinion is no answer, and neither is what the person says elsewhere.
    let opinion = store.write_post(&skipper(1), here, &say("this one", None), 6);
    opinion.expect("post");
    let general = general(&store).id;
    let aside = store.write_post(&Human, general, &say("hello", None), 6);
    aside.expect("post");
    assert_eq!(open(), [first.id, other.id]);

    let answer = store.write_post(&Human, here, &say("The first.", None), 7);
    let answer = answer.expect("post");
    let heard: Vec<&Person> = answer.receipts.iter().map(|r| &r.agent).collect();
    let has = |wanted: AgentId| {
        heard.iter().any(|person| {
            matches!(person, Person::Skipper { agent_id, .. } | Person::Dockmaster { agent_id, .. } if *agent_id == wanted)
        })
    };
    assert!(heard.len() == 2 && has(dock_agent(1)) && has(AgentId::mint(1)));
    assert_eq!(open(), [other.id]);
    let state = |id, post| {
        let page = store.posts(&Human, id, None, None).expect("read");
        page.posts.iter().find(|p| p.id == post).expect("it").ask
    };
    assert_eq!(state(here, first.id), Some(Ask::Answered { by: answer.id }));
    assert_eq!(state(here, answer.id), None);
    let more = store.write_post(&Human, here, &say("Or not.", None), 8);
    let more = more.expect("post").receipts.len();
    assert_eq!(more, 2, "the holder, and the dockmaster as for every post");

    let theirs = store
        .ask(&skipper(1), elsewhere, &say("How?", Some("s")), 8)
        .expect("ask");
    assert_eq!(open(), [other.id, theirs.id]);
    let closed = store.close_agent(&Human, &AgentId::mint(1), None, 9);
    closed.expect("close");
    assert_eq!(state(elsewhere, theirs.id), Some(Ask::Withdrawn));
    let late = store.write_post(&Human, elsewhere, &say("Yes.", None), 10);
    // Its dockmaster is there still, and has asked too.
    assert_eq!(late.expect("post").receipts.len(), 1);
    assert_eq!(state(elsewhere, theirs.id), Some(Ask::Withdrawn));
    assert_eq!(open(), Vec::<i64>::new());
}

#[test]
fn a_skippers_question_is_answered_by_its_dockmaster_or_by_the_person() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let ticket = ready(&store, "t");
    let here = moved(&store, &skipper(1), ticket, TicketAction::Claim).conversation_id;
    let lines = store.conversations(&skipper(1), None, false).expect("list");
    let is_own = |c: &&Conversation| matches!(c.about, ConversationKind::Direct { .. });
    let own_line = lines.iter().find(is_own).expect("a line").id;
    let ask = |caller: &Caller, id, now| store.ask(caller, id, &say("Which?", None), now);
    assert_eq!(refused(ask(&skipper(1), own_line, 5)), Invalid);
    let state = |post: &Post| {
        let page = store.posts(&Human, here, None, None).expect("read");
        page.posts.iter().find(|p| p.id == post.id).expect("it").ask
    };

    let first = ask(&skipper(1), here, 5).expect("ask");
    let colleague = store.write_post(&skipper(2), here, &say("this one", None), 6);
    colleague.expect("post");
    assert_eq!(state(&first), Some(Ask::Open));
    let answer = store.write_post(&dockmaster(1), here, &say("The first.", None), 7);
    let answer = answer.expect("post");
    assert_eq!(state(&first), Some(Ask::Answered { by: answer.id }));
    assert_eq!(answer.receipts.len(), 1);

    // The dockmaster passes the next one on, and what the person says answers both.
    let second = ask(&skipper(1), here, 8).expect("ask");
    let passed_on = ask(&dockmaster(1), here, 9).expect("ask");
    assert_eq!(state(&second), Some(Ask::Open));
    let answer = store.write_post(&Human, here, &say("The second.", None), 10);
    let answer = answer.expect("post");
    let by = Some(Ask::Answered { by: answer.id });
    assert_eq!((state(&second), state(&passed_on)), (by, by));
    assert_eq!(answer.receipts.len(), 2);
}
