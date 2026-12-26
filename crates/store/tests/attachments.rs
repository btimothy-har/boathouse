//! Files with posts: what the store knows of them, and when it lets go.

mod common;

use common::*;
use hopper_domain::AttachmentId;
use hopper_domain::Caller::{self, Human};
use hopper_domain::RefusalKind::{Conflict, Forbidden, Invalid};
use hopper_domain::attachments::{AttachmentType, WAITS_MS};
use hopper_domain::tickets::CloseReason;
use hopper_domain::{SessionId, TokenId};
use hopper_protocol::*;
use hopper_store::{NewToken, Store};

const DAY: i64 = 24 * 60 * 60 * 1000;

fn send(store: &Store, n: u64, now: i64) -> AttachmentId {
    let file = Attachment {
        id: AttachmentId::mint(n),
        name: format!("{n}.png"),
        kind: AttachmentType::Png,
        size: 9,
        removed_at: None,
    };
    store.add_attachment(&Human, &file, now).expect("send");
    file.id
}

fn with(text: &str, files: &[&AttachmentId]) -> WritePost {
    WritePost {
        text: text.into(),
        key: None,
        mentions: vec![],
        attachments: files.iter().map(|&file| file.clone()).collect(),
    }
}

fn general(store: &Store) -> i64 {
    store.channel(&Human, &repo(), "general").expect("general")
}

fn names(post: &Post) -> Vec<&str> {
    post.attachments.iter().map(|f| f.name.as_str()).collect()
}

fn gone(store: &Store, days: u32, now: i64) -> Vec<AttachmentId> {
    let gone = store.let_go_of_attachments(days, now).expect("let go");
    gone.into_iter().map(|file| file.id).collect()
}

#[test]
fn a_post_takes_files_that_wait_and_each_only_once() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let here = general(&store);
    let (one, two) = (send(&store, 1, 10), send(&store, 2, 10));

    let wanted = WritePost {
        key: Some("k".into()),
        ..with("", &[&two, &one])
    };
    let post = store.write_post(&Human, here, &wanted, 20).expect("post");
    assert_eq!(
        (post.text.as_str(), names(&post)),
        ("", vec!["2.png", "1.png"])
    );
    // The same key again is the same post, and not a second one that finds its files taken.
    assert_eq!(
        store.write_post(&Human, here, &wanted, 21),
        Ok(post.clone())
    );

    let write = |caller: &Caller, wanted: &WritePost| store.write_post(caller, here, wanted, 30);
    assert_eq!(refused(write(&Human, &with("again", &[&one]))), Conflict);
    let unknown = AttachmentId::mint(99);
    let three = send(&store, 3, 10);
    assert_eq!(
        refused(write(&Human, &with("x", &[&three, &unknown]))),
        Conflict
    );
    assert_eq!(
        refused(write(&Human, &with("x", &[&three, &three]))),
        Invalid
    );
    assert_eq!(
        refused(write(&foreman(1), &with("x", &[&three]))),
        Forbidden
    );
    assert_eq!(refused(write(&Human, &with(" ", &[]))), Invalid);
    let page = store.posts(&Human, here, None, None).expect("posts");
    assert_eq!(page.posts, [post], "what was refused wrote nothing");
    // And the file that was named beside a wrong one can still be sent.
    write(&Human, &with("now", &[&three])).expect("post");

    drop(store);
    let page = folder
        .open()
        .posts(&Human, here, None, None)
        .expect("posts");
    assert_eq!(names(&page.posts[0]), ["2.png", "1.png"], "after a restart");
}

#[test]
fn files_go_after_their_days_and_the_post_keeps_the_name() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let here = general(&store);
    let (waits, posted, opened) = (send(&store, 1, 0), send(&store, 2, 0), send(&store, 3, 0));
    store
        .write_post(&Human, here, &with("", &[&posted, &opened]), 0)
        .expect("post");
    assert_eq!(gone(&store, 30, WAITS_MS - 1), []);
    assert_eq!(gone(&store, 30, WAITS_MS), std::slice::from_ref(&waits));
    assert_eq!(store.attachment(&waits), Ok(None));

    store.attachment_opened(&opened, 5 * DAY).expect("opened");
    assert_eq!(gone(&store, 30, 30 * DAY - 1), []);
    assert_eq!(gone(&store, 0, 900 * DAY), [], "0 keeps everything");
    let before = store.changes_after(None).expect("the newest").cursor;
    assert_eq!(gone(&store, 30, 30 * DAY), [posted]);
    let told = store.changes_after(Some(before)).expect("changes").changes;
    assert!(matches!(
        told[..],
        [Change {
            body: ChangeBody::Receipt { .. },
            ..
        }]
    ));
    assert_eq!(gone(&store, 30, 30 * DAY), [], "only once");
    assert_eq!(gone(&store, 30, 35 * DAY), [opened]);

    let page = store.posts(&Human, here, None, None).expect("posts");
    let left: Vec<_> = page.posts[0]
        .attachments
        .iter()
        .map(|file| (file.name.as_str(), file.removed_at))
        .collect();
    assert_eq!(left, [("2.png", Some(30 * DAY)), ("3.png", Some(35 * DAY))]);
}

#[test]
fn a_file_stays_while_an_open_ticket_has_or_names_it() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let here = general(&store);
    let [own, in_body, in_post] = [1, 2, 3].map(|n| send(&store, n, 0));
    let numbers = ["own", "body", "post"].map(|title| file(&store, title));
    let line = |at: usize| {
        let ticket = store
            .ticket(&Human, &repo(), numbers[at])
            .expect("a ticket");
        ticket.ticket.conversation_id
    };
    store
        .write_post(&Human, line(0), &with("", &[&own]), 0)
        .expect("post");
    store
        .write_post(&Human, here, &with("", &[&in_body, &in_post]), 0)
        .expect("post");
    let edit = EditTicket {
        body: Some(format!("Like /somewhere/{in_body}.png")),
        ..EditTicket::default()
    };
    store
        .edit_ticket(&foreman(1), &repo(), numbers[1], &edit, 7, 0)
        .expect("edit");
    let named = with(&format!("See {in_post}.png"), &[]);
    store
        .write_post(&foreman(1), line(2), &named, 0)
        .expect("post");
    assert_eq!(gone(&store, 30, 90 * DAY), []);
    for number in numbers {
        let close = TicketAction::Close {
            reason: CloseReason::Dropped,
        };
        moved(&store, &foreman(1), number, close);
    }
    let mut all = gone(&store, 30, 90 * DAY);
    all.sort();
    assert_eq!(all, [own, in_body, in_post]);
}

#[test]
fn telling_an_agent_of_a_file_is_a_use_of_it() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let one = send(&store, 1, 0);
    store
        .write_post(&Human, general(&store), &with("Look", &[&one]), 0)
        .expect("post");
    let session = SessionId::mint(1);
    let token = NewToken {
        id: TokenId::mint(1),
        secret: "a secret",
    };
    store
        .start_session(&session, &floor_agent(1), "one", &token, 1)
        .expect("start");
    let (posts, _) = store.take_new(&session, "call", 9 * DAY).expect("take");
    assert_eq!(posts[0].attachments[0].id, one);
    assert_eq!(gone(&store, 30, 39 * DAY - 1), []);
    assert_eq!(gone(&store, 30, 39 * DAY), [one]);
}
