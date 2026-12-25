//! Reads back the ids and words that the store wrote as text.

use crate::{Result, unreadable};
use boathouse_domain::tickets::TicketState;
use boathouse_domain::{AgentId, BoatId, DockId, PlaceKey, SessionId};

pub(crate) fn agent_id(raw: &str) -> Result<AgentId> {
    AgentId::parse(raw).map_err(|_| unreadable("an agent"))
}

pub(crate) fn boat_id(raw: &str) -> Result<BoatId> {
    BoatId::parse(raw).map_err(|_| unreadable("a boat"))
}

pub(crate) fn dock_id(raw: &str) -> Result<DockId> {
    DockId::parse(raw).map_err(|_| unreadable("a dock"))
}

pub(crate) fn session_id(raw: &str) -> Result<SessionId> {
    SessionId::parse(raw).map_err(|_| unreadable("a session"))
}

pub(crate) fn place_key(raw: &str) -> Result<PlaceKey> {
    PlaceKey::parse(raw).map_err(|_| unreadable("a place"))
}

pub(crate) fn ticket_state(raw: &str) -> Result<TicketState> {
    TicketState::parse(raw).ok_or_else(|| unreadable("a ticket state"))
}
