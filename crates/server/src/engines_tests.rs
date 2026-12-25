//! Agents of one server on different engines.

use super::*;

impl World {
    fn set(&self, work: Work, engine: &str) {
        self.memory().set = vec![(work, engine.into())];
    }

    fn worked(&self) -> Vec<String> {
        std::mem::take(&mut self.memory().worked)
    }
}

#[test]
fn an_agent_goes_on_with_the_engine_it_began_with() {
    let mut world = World::new();
    let dock = world.dock();
    world.opened(&dock, "dock's talk");
    world.set(Work::Skipper, "second");
    let boat = world.boat("one");
    world.opened(&boat, "talk");
    assert_eq!(world.worked(), ["first", "second"]);

    // The setting changes, and the server starts again.
    world.set(Work::Dockmaster, "second");
    world.restart_server();
    for (agent, engine) in [(&boat, "second"), (&dock, "first")] {
        world.crew.restart(&Caller::Human, agent).expect("restarts");
        world.session(agent);
        assert_eq!(world.worked(), [engine]);
        let last = world.store.last_talk(agent).expect("look");
        assert_eq!(last.expect("a talk").engine, engine);
    }
    // Only a new agent takes the new setting.
    let next = world.boat("two");
    world.session(&next);
    assert_eq!(world.worked(), ["first"]);
}

#[test]
fn an_engine_that_cannot_be_used_stops_only_the_agents_that_need_it() {
    let world = World::new();
    let why = "second was signed out: sign in";
    world.set(Work::Skipper, "second");
    world.memory().unusable = HashMap::from([("second".into(), why.into())]);
    let dock = world.dock();
    world.session(&dock);
    let boat = world.boat("one");
    assert_eq!(world.ended(&boat), why);
    assert!(world.memory().copies.is_empty(), "nothing was made for it");

    // It has said nothing yet, so it may as well begin on another engine.
    world.set(Work::Skipper, "third");
    world.crew.restart(&Caller::Human, &boat).expect("restarts");
    world.session(&boat);
    assert_eq!(world.worked(), ["first", "third"]);
}

#[test]
fn each_engine_says_whether_it_can_work() {
    let world = World::new();
    let why = "second was signed out: sign in";
    world.memory().unusable = HashMap::from([("second".into(), why.into())]);
    let engines = world.crew.engines();
    let first = engines
        .iter()
        .find(|one| one.name == "first")
        .expect("first");
    assert_eq!(
        (first.version.as_deref(), &first.problem),
        (Some("1"), &None)
    );
    let second = engines.iter().find(|one| one.name == "second");
    let second = second.expect("second");
    assert_eq!(
        (second.version.as_deref(), second.problem.as_deref()),
        (None, Some(why))
    );
}
