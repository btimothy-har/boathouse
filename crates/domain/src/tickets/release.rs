use super::{Assignment, Change, QueueMove, Standing, Ticket, UpdateKind};

/// Lets go of a held ticket because its holder's session ended. `None` when nobody holds it.
///
/// An assignment to another boat survives, since that boat is still meant to take the ticket. One to the boat that
/// just ended does not.
pub fn release_at_session_end(ticket: &Ticket) -> Option<Change> {
    let hold = ticket.standing.hold()?;
    let assigned_elsewhere = |assignment: &Assignment| hold.holder.boat() != Some(&assignment.boat);
    Some(Change {
        kind: UpdateKind::ReleaseSessionEnd,
        standing: Standing::Ready,
        keeps_assignment: ticket.assignment.as_ref().is_some_and(assigned_elsewhere),
        queue: QueueMove::GoBack,
    })
}
