//! The rig's tests with the fake engine in the server.

use boathouse_rig::{Binary, Rig, guards, phase_2};

#[test]
fn five_agents_outlive_the_server_and_lose_nothing() {
    if let Some(rig) = Rig::new(Binary::WithTheFake, &[]) {
        phase_2(&rig);
    }
}

#[test]
fn agents_write_only_where_they_may() {
    if let Some(rig) = Rig::new(Binary::WithTheFake, &[]) {
        guards(&rig);
    }
}
