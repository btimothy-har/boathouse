//! Tickets: what each state means and who may change it.
//!
//! A ticket's conversation is not here. Airport carried notes as "an update that keeps the state", and a note that
//! arrived just after the ticket moved could claim it for whoever wrote the note. In Boathouse talking is a post in
//! the ticket's conversation, and only an [`Action`] changes a ticket.

mod assignment;
mod filing;
mod labels;
mod moves;
mod queue;
mod release;
mod ticket;

pub use assignment::{
    AssignOutcome, AssignRequest, Assigned, BoatFacts, MAX_ASSIGNMENT_TEXT, Seen, Undo, Undone,
    Withdrawn, assign, assignment_text, undo_assignment, withdraw_assignment,
};
pub use filing::{
    DEFAULT_LIST, Family, MAX_BODY, MAX_LIST, MAX_TITLE, NewTicket, body, check_new_parent,
    check_place, list_limit, may_edit, parent_for_new, title, waits_for,
};
pub use labels::{LabelColour, MAX_LABEL, MAX_LABELS, label, labels};
pub use moves::{Action, Change, Decision, Facts, MAX_LINK, MAX_TEXT, decide, link, text};
pub use queue::{QueueMove, arrange};
pub use release::release_at_session_end;
pub(crate) use ticket::words;
pub use ticket::{
    Assignment, CloseReason, Hold, LinkKind, Standing, Ticket, TicketNumber, TicketState,
    UpdateKind,
};
