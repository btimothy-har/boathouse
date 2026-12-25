use crate::{Rig, until};
use serde_json::{Value, json};

const READY: &[&str] = &["idle", "done"];

/// Two engines in one server. The one it has first runs a dockmaster and the fake a skipper, side by side. Both stay
/// where they are when the settings are turned round, and an engine that is not there stops nobody else.
pub fn two_engines(rig: &Rig, first: &str) {
    rig.set("engines", &json!({"skipper": "fake"}));
    let server = rig.serve();
    let dock = server.open_dock(&rig.repository);
    let boat = server.open_boat(&rig.repository, "avocet");
    for (agent, words) in [(&dock, "from the dock"), (&boat, "from the boat")] {
        agent.reaches(READY);
        agent.answers(words);
    }
    let ids = [dock.id.clone(), boat.id.clone()];
    server.kill();

    rig.set("engines", &json!({"dockmaster": "fake", "skipper": first}));
    let place = rig.repository.display().to_string();
    rig.set("place_engines", &json!({place: {"skipper": "nowhere"}}));
    let server = rig.serve();
    let agents = ids.map(|id| server.agent(&id));
    for (agent, before) in agents.iter().zip(["from the dock", "from the boat"]) {
        agent.act("/restart");
        agent.reaches(READY);
        agent.answers("on we go");
        let said = |entry: &Value| entry.to_string().contains(before);
        assert!(agent.transcript().iter().any(said), "the same conversation");
    }
    let stuck = server.open_boat(&rig.repository, "bittern");
    let why = until("the reason", || {
        stuck.now()["why"].as_str().map(str::to_owned)
    });
    assert!(why.contains("no engine called \"nowhere\""), "{why}");
    agents[0].answers("nobody else minds");
}
