//! What agents made in a repository, as the store keeps it.

mod common;

use boathouse_domain::leftovers::{Change, Thing, Touch};
use boathouse_domain::{BoatId, SessionId};
use common::{Folder, crew};

fn touch(name: &str, change: Change, session: u64, at: i64) -> Touch {
    Touch {
        repository: "/work/repo".into(),
        thing: Thing::Branch(name.into()),
        change,
        boat: Some(BoatId::mint(session)),
        session: Some(SessionId::mint(session)),
        at,
    }
}

#[test]
fn only_what_was_made_is_known_until_it_is_gone() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    // A store from a backup knows neither the session nor the boat.
    store
        .touched(&[
            touch("theirs", Change::Touched, 99, 5),
            touch("one", Change::Made, 99, 5),
            touch("one", Change::Touched, 99, 9),
            // The clock was put back.
            touch("one", Change::Touched, 99, 7),
        ])
        .expect("writes");
    let seen = || {
        let all = store.leftovers().expect("reads").into_iter();
        all.map(|one| (one.thing, one.made_at, one.touched_at, one.in_use))
            .collect::<Vec<_>>()
    };
    assert_eq!(seen(), [(Thing::Branch("one".into()), 5, 9, false)]);
    // Deleted and made again.
    let again = [
        touch("one", Change::Gone, 99, 10),
        touch("one", Change::Made, 99, 11),
    ];
    store.touched(&again).expect("writes");
    assert_eq!(seen(), [(Thing::Branch("one".into()), 11, 11, false)]);
    store.touched(&again[..1]).expect("writes");
    assert_eq!(seen(), []);
}
