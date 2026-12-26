//! Channels, posts and read marks.

mod common;

use common::*;
use hopper_domain::AgentId;
use hopper_domain::Caller::{self, Human};
use hopper_domain::RefusalKind::{Conflict, Forbidden, NotFound};
use hopper_domain::tickets::CloseReason;
use hopper_protocol::*;
use hopper_store::Store;

fn say(text: &str, key: Option<&str>) -> WritePost {
    WritePost {
        text: text.into(),
        key: key.map(str::to_owned),
        mentions: vec![],
        attachments: vec![],
    }
}

fn channel(name: &str) -> OpenChannel {
    OpenChannel {
        worksite: repo(),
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
        refused(store.write_post(&foreman(1), id, &say("x", Some("k")), 9)),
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
                .write_post(&foreman(1), id, &say(t, None), 5)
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
    assert_eq!(refused(store.mark_read(&foreman(1), id, 1, 9)), Forbidden);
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
    refused_to(&foreman(1));
    refused_to(&operator(1));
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
fn a_foreman_is_told_the_open_channels_of_its_worksite_and_nothing_else() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    file(&store, "has a conversation too");
    let open = |worksite, name: &str| {
        let wanted = OpenChannel {
            worksite,
            name: name.into(),
        };
        store.open_channel(&Human, &wanted, 5).expect("open").id
    };
    open(repo(), "release");
    let design = open(repo(), "design");
    open(other(), "elsewhere");
    let listed = |floor, worksite| store.open_channels(&foreman(floor), &worksite);
    let archive = |archived| {
        store
            .archive_channel(&Human, design, archived, 6)
            .expect("archive");
    };
    let all = Ok(["design", "general", "release"].map(String::from).to_vec());
    assert_eq!(listed(1, repo()), all);
    archive(true);
    assert_eq!(
        listed(1, repo()),
        Ok(["general", "release"].map(String::from).to_vec())
    );
    archive(false);
    assert_eq!(listed(1, repo()), all);
    assert_eq!(
        listed(3, other()),
        Ok(["elsewhere", "general"].map(String::from).to_vec())
    );
    assert_eq!(
        refused(store.open_channels(&operator(1), &repo())),
        Forbidden
    );
}

#[test]
fn an_operator_sees_and_uses_its_own_line_and_its_worksites_tickets_only() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let number = file(&store, "t");
    let id = store
        .ticket(&Human, &repo(), number)
        .expect("get")
        .ticket
        .conversation_id;
    let seen = store
        .conversations(&operator(1), None, false)
        .expect("list");
    let [line, ticket] = seen.as_slice() else {
        panic!("{seen:?}");
    };
    assert_eq!(ticket.id, id);
    let own = AgentId::mint(1);
    assert!(matches!(
        &line.about,
        ConversationKind::Direct { agent: Person::Operator { agent_id, .. } } if *agent_id == own
    ));
    store
        .write_post(&operator(1), id, &say("on it", None), 5)
        .expect("post");
    for (caller, conversation) in [(operator(1), general(&store).id), (operator(5), id)] {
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
    let ticket = moved(&store, &foreman(1), number, close);
    assert_eq!(names(&store, false), ["general", "#1"]);
    store
        .mark_read(&Human, ticket.conversation_id, i64::MAX, 9)
        .expect("mark");
    assert_eq!(names(&store, false), ["general"]);
}

#[test]
fn a_question_is_a_post_and_so_is_its_answer() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let ticket = ready(&store, "t");
    let here = moved(&store, &operator(1), ticket, TicketAction::Claim).conversation_id;
    let hears = |post: &Post| -> Vec<Person> {
        let receipts = post.receipts.iter();
        receipts.map(|receipt| receipt.agent.clone()).collect()
    };
    let is_boss = |all: &[Person]| matches!(all, [Person::Foreman { agent_id, .. }] if *agent_id == floor_agent(1));
    let question = WritePost {
        mentions: vec![floor_agent(1)],
        ..say("Which?", None)
    };
    let asked = store.write_post(&operator(1), here, &question, 5);
    assert!(is_boss(&hears(&asked.expect("post"))));
    let answer = store.write_post(&foreman(1), here, &say("The first.", None), 6);
    assert!(matches!(
        hears(&answer.expect("post"))[..],
        [Person::Operator { .. }]
    ));

    // What only the person can decide goes to them in a channel, and so comes their answer.
    let general = general(&store).id;
    let asked = store.write_post(&foreman(1), general, &say("Which?", None), 7);
    assert_eq!(hears(&asked.expect("post")), []);
    let answer = store.write_post(&Human, general, &say("The second.", None), 8);
    assert!(is_boss(&hears(&answer.expect("post"))));
}

#[test]
fn a_summary_takes_the_place_of_the_one_it_was_made_from_and_of_no_other() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let id = general(&store).id;
    let fill = || {
        let long = "é".repeat(8000);
        let ids = (0..12).map(|_| store.write_post(&Human, id, &say(&long, None), 5));
        ids.map(|post| post.expect("post").id).collect::<Vec<_>>()
    };
    assert_eq!(store.due_fold(&[]), Ok(None));
    let ids = fill();
    let due = store.due_fold(&[]).expect("reads").expect("due");
    let folded: Vec<i64> = due.posts.iter().map(|post| post.id).collect();
    assert_eq!((folded, due.summary.clone()), (ids[..2].to_vec(), None));
    assert_eq!(
        (due.worksite.clone(), due.channel.as_str()),
        (repo(), "general")
    );
    assert_eq!(store.due_fold(&[id]), Ok(None), "left alone");

    store.fold(&due, "First.", 6).expect("fold");
    assert_eq!(store.due_fold(&[]), Ok(None));
    fill();
    let next = store.due_fold(&[]).expect("reads").expect("due");
    assert_eq!(next.posts[0].id, ids[2]);
    assert_eq!(next.summary.as_ref().map(|s| s.through), Some(ids[1]));
    store.fold(&next, "Second.", 7).expect("fold");
    // These came too late: another summary stands there by now.
    store.fold(&due, "First again.", 8).expect("fold");
    store.fold(&next, "Second again.", 8).expect("fold");
    let all = store.summaries(&repo()).expect("reads");
    let all: Vec<_> = all
        .iter()
        .map(|(at, s)| (at.as_str(), s.text.as_str()))
        .collect();
    assert_eq!(all, [("general", "Second.")]);
    assert_eq!(store.summaries(&other()), Ok(vec![]));
    let page = store.posts(&Human, id, None, None).expect("posts");
    assert_eq!(
        (page.posts.len(), page.older),
        (24, false),
        "every post stays"
    );
}
