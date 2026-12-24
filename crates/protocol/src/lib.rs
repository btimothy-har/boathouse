//! The shapes that cross the wire. No rules live here: a field that holds a checked word uses the domain's own type, so
//! a malformed id or an unknown state never gets past reading the request.

mod changes;
mod people;
mod scratchpad;
mod tickets;

pub use changes::{Change, ChangeBody, ChangesResponse};
pub use people::{BoatRef, Person};
pub use scratchpad::{EntriesResponse, Entry, StrikeEntry, WriteEntry};
pub use tickets::{
    ActOnTicket, AssignResponse, AssignTicket, ChildCount, EditTicket, FileTicket, HistoryItem,
    LabelInUse, LabelsResponse, Link, SeenHolder, Ticket, TicketAction, TicketDetail, TicketLabel,
    TicketRef, TicketsResponse,
};

use serde::{Deserialize, Serialize};

/// The body of every refused or failed request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorResponse {
    /// `invalid`, `forbidden`, `not_found`, `conflict` or `internal`.
    pub error: String,
    pub message: String,
}

#[cfg(test)]
mod tests;
