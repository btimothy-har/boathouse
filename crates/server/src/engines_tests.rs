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
    let floor = world.floor();
    world.opened(&floor, "floor's talk");
    world.set(Work::Operator, "second");
    let job = world.job("one");
    world.opened(&job, "talk");
    assert_eq!(world.worked(), ["first", "second"]);

    // The setting changes, and the server starts again.
    world.set(Work::Foreman, "second");
    world.restart_server();
    for (agent, engine) in [(&job, "second"), (&floor, "first")] {
        world.crew.restart(&Caller::Human, agent).expect("restarts");
        world.session(agent);
        assert_eq!(world.worked(), [engine]);
        let last = world.store.last_talk(agent).expect("look");
        assert_eq!(last.expect("a talk").engine, engine);
    }
    // Only a new agent takes the new setting.
    let next = world.job("two");
    world.session(&next);
    assert_eq!(world.worked(), ["first"]);
}

#[test]
fn an_engine_that_cannot_be_used_stops_only_the_agents_that_need_it() {
    let world = World::new();
    let why = "second was signed out: sign in";
    world.set(Work::Operator, "second");
    world.memory().unusable = HashMap::from([("second".into(), why.into())]);
    let floor = world.floor();
    world.session(&floor);
    let job = world.job("one");
    assert_eq!(world.ended(&job), why);
    assert!(world.memory().copies.is_empty(), "nothing was made for it");

    // It has said nothing yet, so it may as well begin on another engine.
    world.set(Work::Operator, "third");
    world.crew.restart(&Caller::Human, &job).expect("restarts");
    world.session(&job);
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
