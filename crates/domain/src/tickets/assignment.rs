use super::{Assignment, Standing, Ticket, TicketNumber, moves::check_same_dock};
use crate::{AgentId, BoatId, Caller, DockId, Holder, Refusal, text as length};

pub const MAX_ASSIGNMENT_TEXT: usize = 2000;

/// The boat a ticket is being assigned to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoatFacts {
    pub id: BoatId,
    pub dock: DockId,
    pub open: bool,
    /// Whether its dock works in the ticket's place. A skipper cannot reach a ticket anywhere else.
    pub in_place: bool,
}

/// Who the caller saw holding the ticket when it decided to assign it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seen {
    Human,
    Dockmaster(AgentId),
    Skipper(BoatId),
}

impl Seen {
    fn is(&self, holder: &Holder) -> bool {
        match (self, holder) {
            (Self::Human, Holder::Human) => true,
            (Self::Dockmaster(seen), Holder::Dockmaster { agent, .. }) => seen == agent,
            (Self::Skipper(seen), Holder::Skipper { boat, .. }) => seen == boat,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssignRequest<'a> {
    pub boat: &'a BoatFacts,
    pub seen_holder: Option<&'a Seen>,
    /// The boat whose skipper wrote the ticket's newest `done`, if a skipper did.
    pub last_finished_by: Option<&'a BoatId>,
    /// When an earlier assignment to this boat was withdrawn, if it was.
    pub withdrawn_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssignOutcome {
    /// Someone the caller did not know about holds the ticket now. Nothing is written, so it can look again.
    HolderChanged,
    Assigned(Assigned),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assigned {
    pub assignment: Assignment,
    /// The boat finished this ticket before and is being asked to do more on it.
    pub sent_back: bool,
    pub undo: Undo,
}

/// What it takes to undo one assignment whose boat could not be told about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undo {
    pub serial: u32,
    pub previous: Option<Assignment>,
    pub withdrawn_at: Option<i64>,
}

/// Decides an assignment. It does not move the ticket: the boat still has to claim it.
pub fn assign(
    ticket: &Ticket,
    caller: &Caller,
    request: AssignRequest<'_>,
) -> Result<AssignOutcome, Refusal> {
    let number = ticket.number;
    check_may_assign(caller)?;
    if let Standing::Closed(_) = ticket.standing {
        return Err(Refusal::conflict(format!("ticket {number} is closed")));
    }
    let boat = request.boat;
    if !boat.open {
        return Err(Refusal::conflict(format!("boat {} is closed", boat.id)));
    }
    if !boat.in_place {
        return Err(Refusal::invalid(format!(
            "boat {} works in another place than ticket {number}",
            boat.id
        )));
    }
    if caller.dock().is_some_and(|dock| *dock != boat.dock) {
        return Err(Refusal::forbidden(
            "a dockmaster may assign tickets only to its own boats",
        ));
    }
    check_same_dock(ticket, caller)?;
    if ticket.standing == Standing::New {
        return Err(Refusal::conflict(format!(
            "ticket {number} is new: promote it to ready first"
        )));
    }
    if let Some(hold) = ticket.standing.hold() {
        let known = request
            .seen_holder
            .is_some_and(|seen| seen.is(&hold.holder));
        if !known && hold.holder.boat() != Some(&boat.id) {
            return Ok(AssignOutcome::HolderChanged);
        }
    }
    let serial = ticket.assignments_made + 1;
    Ok(AssignOutcome::Assigned(Assigned {
        assignment: Assignment {
            boat: boat.id.clone(),
            serial,
        },
        sent_back: ticket.standing == Standing::Done && request.last_finished_by == Some(&boat.id),
        undo: Undo {
            serial,
            previous: ticket.assignment.clone(),
            withdrawn_at: request.withdrawn_at,
        },
    }))
}

/// The ticket's assignment and the boat's withdrawal after an undo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undone {
    pub assignment: Option<Assignment>,
    /// The withdrawal to put back for the boat that was assigned.
    pub withdrawn_at: Option<i64>,
}

/// Puts back what an assignment replaced, unless the ticket has been claimed or assigned again since.
///
/// Airport compared the ticket's last change time instead. Promoting any other ticket changed that time, so the undo
/// was skipped and the ticket stayed assigned to a boat that never heard of it.
pub fn undo_assignment(ticket: &Ticket, undo: &Undo) -> Option<Undone> {
    let current = ticket.assignment.as_ref()?;
    (current.serial == undo.serial).then(|| Undone {
        assignment: undo.previous.clone(),
        withdrawn_at: undo.withdrawn_at,
    })
}

/// The boat whose assignment ends. Until it is assigned again it may not claim the ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Withdrawn {
    pub ticket: TicketNumber,
    pub boat: BoatId,
}

/// `None` when the ticket is not assigned.
pub fn withdraw_assignment(ticket: &Ticket, caller: &Caller) -> Result<Option<Withdrawn>, Refusal> {
    check_may_assign(caller)?;
    check_same_dock(ticket, caller)?;
    Ok(ticket.assignment.as_ref().map(|assignment| Withdrawn {
        ticket: ticket.number,
        boat: assignment.boat.clone(),
    }))
}

/// What to tell the boat, trimmed. Blank counts as nothing to say.
pub fn assignment_text(raw: Option<&str>) -> Result<Option<String>, Refusal> {
    let text = length::at_most(raw.unwrap_or_default(), MAX_ASSIGNMENT_TEXT, || {
        format!("an assignment has a text of at most {MAX_ASSIGNMENT_TEXT} characters")
    })?;
    Ok((!text.is_empty()).then_some(text))
}

fn check_may_assign(caller: &Caller) -> Result<(), Refusal> {
    if caller.runs_the_board() {
        Ok(())
    } else {
        Err(Refusal::forbidden("a skipper may not assign tickets"))
    }
}
