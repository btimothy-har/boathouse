//! Phase 2's test with the fake engine in the server.

use boathouse_rig::{Binary, Rig, phase_2};

#[test]
fn five_agents_outlive_the_server_and_lose_nothing() {
    if let Some(rig) = Rig::new(Binary::WithTheFake, &[]) {
        phase_2(&rig);
    }
}
