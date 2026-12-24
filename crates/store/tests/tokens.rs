//! Signing in, and what ends it.

mod common;

use boathouse_domain::RefusalKind::Forbidden;
use boathouse_domain::{AgentId, BoatId, Caller, TokenId};
use boathouse_store::{BROWSER_LIFE, LINK_LIFE, NewToken, Store, TokenKind};
use common::*;

fn token(n: u64, secret: &str) -> NewToken<'_> {
    NewToken {
        id: TokenId::mint(n),
        secret,
    }
}

fn kind(store: &Store, secret: &str, now: i64) -> Option<TokenKind> {
    store
        .identify(secret, now)
        .expect("look up")
        .map(|c| c.kind)
}

#[test]
fn a_link_signs_one_browser_in_once() {
    let folder = Folder::new();
    let store = folder.open();
    store.set_key(&token(1, "key"), 0).expect("key");
    let until = store.add_link(&token(2, "link"), 0).expect("link");
    assert_eq!(until, LINK_LIFE);
    assert_eq!(kind(&store, "link", 1), None, "a link is not a sign-in");
    store
        .use_link("link", &token(3, "browser"), 1)
        .expect("use");
    assert_eq!(kind(&store, "browser", 2), Some(TokenKind::Browser));
    assert_eq!(kind(&store, "browser", 1 + BROWSER_LIFE), None);
    assert_eq!(
        refused(store.use_link("link", &token(4, "again"), 2)),
        Forbidden
    );
    store.add_link(&token(5, "late"), 0).expect("link");
    assert_eq!(
        refused(store.use_link("late", &token(6, "x"), LINK_LIFE)),
        Forbidden
    );
    assert_eq!(refused(store.use_link("key", &token(7, "y"), 2)), Forbidden);

    assert_eq!(store.still_valid(&TokenId::mint(3), 2), Ok(true));
    store.end_token(&TokenId::mint(3), 3).expect("end");
    assert_eq!(kind(&store, "browser", 4), None);
    assert_eq!(store.still_valid(&TokenId::mint(3), 4), Ok(false));
}

#[test]
fn a_new_key_signs_everybody_out_and_the_same_key_nobody() {
    let folder = Folder::new();
    let store = folder.open();
    store.set_key(&token(1, "key"), 0).expect("key");
    store.add_link(&token(2, "link"), 0).expect("link");
    store
        .use_link("link", &token(3, "browser"), 1)
        .expect("use");
    store.set_key(&token(4, "key"), 2).expect("the same");
    assert_eq!(kind(&store, "browser", 2), Some(TokenKind::Browser));
    store.set_key(&token(5, "other"), 3).expect("another");
    assert_eq!(kind(&store, "key", 4), None);
    assert_eq!(kind(&store, "browser", 4), None);
    assert_eq!(kind(&store, "other", 4), Some(TokenKind::Key));
}

#[test]
fn an_agent_has_one_credential_that_ends_with_its_boat() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let agent = AgentId::mint(1);
    store
        .add_agent_token(&agent, &token(1, "one"), 5)
        .expect("one");
    store
        .add_agent_token(&agent, &token(2, "two"), 6)
        .expect("two");
    assert_eq!(kind(&store, "one", 7), None);
    let found = store.identify("two", 7).expect("look up").expect("valid");
    assert_eq!(found.caller, skipper(1));
    store.close_boat(&BoatId::mint(1), 8).expect("close");
    assert_eq!(kind(&store, "two", 9), None);
    assert_eq!(
        refused(store.add_agent_token(&agent, &token(3, "x"), 9)),
        Forbidden
    );
}

#[test]
fn no_secret_is_in_the_file_and_old_ones_are_forgotten() {
    let folder = Folder::new();
    let store = folder.open();
    store
        .set_key(&token(1, "a-very-secret-key"), 0)
        .expect("key");
    store
        .add_link(&token(2, "a-very-secret-link"), 0)
        .expect("link");
    for name in ["boathouse.db", "boathouse.db-wal"] {
        let bytes = std::fs::read(folder.0.join(name)).expect("read");
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("a-very-secret"), "{name}");
    }
    store.prune_tokens(LINK_LIFE).expect("prune");
    let left: i64 = folder
        .raw()
        .query_row("SELECT COUNT(*) FROM tokens", [], |r| r.get(0))
        .expect("count");
    assert_eq!(left, 1);
    let found = store.identify("a-very-secret-key", 1).expect("look up");
    assert_eq!(found.expect("valid").caller, Caller::Human);
}
