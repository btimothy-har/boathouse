use super::{Assignment, Change, QueueMove, Standing, Ticket, UpdateKind};

/// Lets go of a held ticket because its holder's session ended. `None` when nobody holds it.
///
/// An assignment to another job survives, since that job is still meant to take the ticket. One to the job that
/// just ended does not.
pub fn release_at_session_end(ticket: &Ticket) -> Option<Change> {
    let hold = ticket.standing.hold()?;
    let assigned_elsewhere = |assignment: &Assignment| hold.holder.job() != Some(&assignment.job);
    Some(Change {
        kind: UpdateKind::ReleaseSessionEnd,
        standing: Standing::Ready,
        keeps_assignment: ticket.assignment.as_ref().is_some_and(assigned_elsewhere),
        queue: QueueMove::GoBack,
    })
}
