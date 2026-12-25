//! The rig's tests with the fake engine in the server.

use boathouse_rig::{
    AfterStop, Binary, Rig, by_hand, comes_back, guards, in_a_workspace, own_folders, phase_2,
    phase_3, two_engines, upgrade,
};

#[test]
fn five_agents_outlive_the_server_and_lose_nothing() {
    if let Some(rig) = Rig::new(Binary::WithTheFake, &[]) {
        phase_2(&rig);
    }
}

#[test]
fn every_post_arrives_once_and_a_stopped_agent_goes_on() {
    if let Some(rig) = Rig::new(Binary::WithTheFake, &[]) {
        phase_3(&rig, AfterStop::TakesPosts);
    }
}

#[test]
fn an_upgrade_leaves_the_agents_working() {
    if let Some(rig) = Rig::new(Binary::WithTheFake, &[]) {
        upgrade(&rig);
    }
}

#[test]
fn a_core_that_is_gone_is_started_and_the_agent_goes_on() {
    if let Some(rig) = Rig::new(Binary::WithTheFake, &[]) {
        comes_back(&rig);
    }
}

#[test]
fn a_person_works_from_a_terminal() {
    if let Some(rig) = Rig::new(Binary::WithTheFake, &[]) {
        by_hand(&rig);
    }
}

#[test]
fn a_workspace_shows_a_dockmaster_with_its_skippers() {
    if let Some(rig) = Rig::new(Binary::WithTheFake, &[]) {
        in_a_workspace(&rig);
    }
}

#[test]
fn agents_write_only_where_they_may() {
    if let Some(rig) = Rig::new(Binary::WithTheFake, &[]) {
        guards(&rig);
    }
}

#[test]
fn agents_of_one_server_stay_on_the_engine_they_began_with() {
    if let Some(rig) = Rig::new(Binary::WithTheFake, &[]) {
        two_engines(&rig, "fake");
    }
}

#[test]
fn checkouts_go_where_the_person_wants_them_with_what_they_named() {
    if let Some(rig) = Rig::new(Binary::WithTheFake, &[]) {
        own_folders(&rig);
    }
}
