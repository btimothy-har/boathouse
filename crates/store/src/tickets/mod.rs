//! Tickets. Each write loads what the rules ask for, lets `boathouse-domain` decide, and writes its answer.

mod assign;
mod edit;
mod file;
mod labels;
mod moves;
mod read;

pub(crate) use assign::withdraw_all;
pub(crate) use moves::release_held;
pub(crate) use read::refs;

pub use assign::Assigned;
pub use read::TicketFilter;

use crate::{Result, conversations, fleet, people, unreadable};
use boathouse_domain::deliveries::dockmaster_hears;
use boathouse_domain::tickets::{
    Assignment, CloseReason, Hold, Standing, Ticket, TicketNumber, TicketState,
};
use boathouse_domain::{Actor, AgentId, BoatId, Holder, PlaceKey, Refusal};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

/// A ticket's row id. Never leaves the store: everybody else says a place and a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RowId(i64);

/// One ticket as the rules see it, with what the store needs to write about it.
struct Row {
    id: RowId,
    place: PlaceKey,
    conversation: i64,
    parent: Option<TicketNumber>,
    /// The rank it had when it last left the queue.
    last_rank: Option<u32>,
    ticket: Ticket,
}

fn load(db: &Connection, place: &PlaceKey, number: TicketNumber) -> Result<Row> {
    struct Raw {
        id: i64,
        conversation: i64,
        parent: Option<u32>,
        last_rank: Option<u32>,
        state: String,
        closed_as: Option<String>,
        holder: Option<people::Named>,
        held_since: Option<i64>,
        boat: Option<String>,
        serial: Option<u32>,
        made: u32,
    }
    let raw = db
        .prepare_cached(
            "SELECT t.id, c.id, p.number, t.last_rank, t.state, t.closed_as, t.held_since,
                 t.assigned_boat, t.assignment_serial, t.assignments_made, t.holder_kind, t.holder_agent
             FROM tickets t JOIN conversations c ON c.ticket_id = t.id LEFT JOIN tickets p ON p.id = t.parent
             WHERE t.place = ?1 AND t.number = ?2",
        )?
        .query_row(params![place.as_str(), number.0], |r| {
            Ok(Raw {
                id: r.get(0)?,
                conversation: r.get(1)?,
                parent: r.get(2)?,
                last_rank: r.get(3)?,
                state: r.get(4)?,
                closed_as: r.get(5)?,
                held_since: r.get(6)?,
                boat: r.get(7)?,
                serial: r.get(8)?,
                made: r.get(9)?,
                holder: people::Named::from_row(r, 10)?,
            })
        })
        .optional()?
        .ok_or_else(|| no_ticket(number))?;

    let hold = || -> Result<Hold> {
        let (Some(named), Some(since)) = (&raw.holder, raw.held_since) else {
            return Err(unreadable("a held ticket"));
        };
        let person = people::People::load(db, [Some(named)])?.get(named)?;
        Ok(Hold {
            holder: people::holder(&person)?,
            since,
        })
    };
    let standing = match state(&raw.state)? {
        TicketState::New => Standing::New,
        TicketState::Ready => Standing::Ready,
        TicketState::Claimed => Standing::Claimed(hold()?),
        TicketState::Blocked => Standing::Blocked(hold()?),
        TicketState::Done => Standing::Done,
        TicketState::Closed => Standing::Closed(
            closed_as(raw.closed_as.as_deref())?.ok_or_else(|| unreadable("a closed ticket"))?,
        ),
    };
    let assignment = match (raw.boat, raw.serial) {
        (Some(boat), Some(serial)) => Some(Assignment {
            boat: BoatId::parse(&boat).map_err(|_| unreadable("a boat"))?,
            serial,
        }),
        _ => None,
    };
    Ok(Row {
        id: RowId(raw.id),
        place: place.clone(),
        conversation: raw.conversation,
        parent: raw.parent.map(TicketNumber),
        last_rank: raw.last_rank,
        ticket: Ticket {
            number,
            standing,
            assignment,
            assignments_made: raw.made,
        },
    })
}

fn no_ticket(number: TicketNumber) -> Refusal {
    Refusal::not_found(format!("there is no ticket {number} in this place"))
}

fn state(raw: &str) -> Result<TicketState> {
    TicketState::parse(raw).ok_or_else(|| unreadable("a ticket state"))
}

fn closed_as(raw: Option<&str>) -> Result<Option<CloseReason>> {
    raw.map(|raw| CloseReason::parse(raw).ok_or_else(|| unreadable("a close reason")))
        .transpose()
}

/// The row id behind a number, when there is such a ticket.
fn row_id(db: &Connection, place: &PlaceKey, number: TicketNumber) -> Result<Option<RowId>> {
    Ok(db
        .prepare_cached("SELECT id FROM tickets WHERE place = ?1 AND number = ?2")?
        .query_row(params![place.as_str(), number.0], |r| r.get(0))
        .optional()?
        .map(RowId))
}

impl Row {
    fn touch(&self, tx: &Transaction<'_>, now: i64) -> Result<()> {
        tx.prepare_cached("UPDATE tickets SET updated_at = ?2 WHERE id = ?1")?
            .execute(params![self.id.0, now])?;
        Ok(())
    }

    /// The agent that held the ticket when this row was read.
    fn holder(&self) -> Option<&AgentId> {
        match &self.ticket.standing {
            Standing::Claimed(hold) | Standing::Blocked(hold) => match &hold.holder {
                Holder::Human => None,
                Holder::Dockmaster { agent, .. } | Holder::Skipper { agent, .. } => Some(agent),
            },
            Standing::New | Standing::Ready | Standing::Done | Standing::Closed(_) => None,
        }
    }

    /// Writes an entry in the ticket's conversation and announces it. It is also for the agent that held the ticket
    /// before the change, which has to hear that somebody else moved it, and for a dockmaster that has something to decide.
    fn say(
        &self,
        tx: &Transaction<'_>,
        author: &Actor,
        entry: &conversations::NewPost<'_>,
        now: i64,
    ) -> Result<i64> {
        let over = match entry.change {
            Some(change) if dockmaster_hears(change) => fleet::dockmaster_over(tx, author)?,
            _ => None,
        };
        let entry = conversations::NewPost {
            audience: conversations::Audience {
                holder: self.holder(),
                addressed: entry.audience.addressed.or(over.as_ref()),
                ..entry.audience
            },
            ..*entry
        };
        conversations::say(tx, self.conversation, author, &entry, now)
    }
}
