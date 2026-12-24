use super::{Row, load, read};
use crate::{
    Result, Store, changes,
    conversations::{Audience, NewPost, find_key, key_taken},
    fleet, unreadable,
};
use boathouse_domain::conversations;
use boathouse_domain::deliveries::Origin;
use boathouse_domain::tickets::{
    self, AssignOutcome, AssignRequest, Assignment, BoatFacts, Seen, TicketNumber, Undo,
    assignment_text, check_place, undo_assignment, withdraw_assignment,
};
use boathouse_domain::{BoatId, Caller, DockId, PlaceKey, Refusal};
use boathouse_protocol::{AssignResponse, AssignTicket, ChangeBody, Ticket};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

/// What an assignment did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assigned {
    pub response: AssignResponse,
    /// Takes this one assignment back, for when the boat could not be told. Absent when nothing was assigned.
    pub undo: Option<Undo>,
}

impl Store {
    /// Assigns a ticket to a boat. What the boat is told becomes a post in the ticket's conversation.
    pub fn assign_ticket(
        &self,
        caller: &Caller,
        place: &PlaceKey,
        number: TicketNumber,
        wanted: &AssignTicket,
        now: i64,
    ) -> Result<Assigned> {
        check_place(caller, place)?;
        let words = assignment_text(wanted.text.as_deref())?;
        let key = wanted.key.as_deref().map(conversations::key).transpose()?;
        let seen = wanted.seen_holder.clone().map(Seen::from);
        self.write(|tx| {
            let row = load(tx, place, number)?;
            if let Some(key) = &key
                && let Some(used) = find_key(tx, key)?
            {
                let same = used.conversation == row.conversation
                    && used.author == caller.as_actor()
                    && used.change.is_none();
                if !same {
                    return Err(key_taken().into());
                }
                return Ok(Assigned {
                    response: AssignResponse {
                        assigned: true,
                        sent_back: false,
                        ticket: read::one(tx, place, number)?,
                    },
                    undo: None,
                });
            }
            let boat = boat(tx, &wanted.boat_id, place)?;
            let finished_by = last_finished_by(tx, &row)?;
            let request = AssignRequest {
                boat: &boat,
                seen_holder: seen.as_ref(),
                last_finished_by: finished_by.as_ref(),
                withdrawn_at: withdrawn_at(tx, &row, &boat.id)?,
            };
            let assigned = match tickets::assign(&row.ticket, caller, request)? {
                AssignOutcome::HolderChanged => None,
                AssignOutcome::Assigned(assigned) => Some(assigned),
            };
            if let Some(assigned) = &assigned {
                set(tx, &row, Some(&assigned.assignment), now)?;
                tx.prepare_cached("UPDATE tickets SET assignments_made = ?2 WHERE id = ?1")?
                    .execute(params![row.id.0, assigned.assignment.serial])?;
                tx.prepare_cached(
                    "DELETE FROM ticket_withdrawals WHERE ticket_id = ?1 AND boat_id = ?2",
                )?
                .execute(params![row.id.0, boat.id.as_str()])?;
                if let Some(words) = &words {
                    let skipper = fleet::skipper_of(tx, &boat.id)?;
                    let entry = NewPost {
                        text: words,
                        change: None,
                        key: key.as_deref(),
                        origin: Origin::Written,
                        audience: Audience {
                            addressed: Some(&skipper),
                            ..Audience::default()
                        },
                    };
                    row.say(tx, &caller.as_actor(), &entry, now)?;
                }
            }
            Ok(Assigned {
                response: AssignResponse {
                    assigned: assigned.is_some(),
                    sent_back: assigned.as_ref().is_some_and(|a| a.sent_back),
                    ticket: read::one(tx, place, number)?,
                },
                undo: assigned.map(|a| a.undo),
            })
        })
    }

    /// Puts back what an assignment replaced. `false` when the ticket was claimed or assigned again since.
    pub fn undo_assignment(
        &self,
        place: &PlaceKey,
        number: TicketNumber,
        undo: &Undo,
        now: i64,
    ) -> Result<bool> {
        self.write(|tx| {
            let row = load(tx, place, number)?;
            let (Some(undone), Some(current)) =
                (undo_assignment(&row.ticket, undo), &row.ticket.assignment)
            else {
                return Ok(false);
            };
            set(tx, &row, undone.assignment.as_ref(), now)?;
            if let Some(at) = undone.withdrawn_at {
                withdraw(tx, &row, &current.boat, at)?;
            }
            Ok(true)
        })
    }

    /// Takes the ticket's assignment back. The boat may not claim it until it is assigned again.
    pub fn withdraw_assignment(
        &self,
        caller: &Caller,
        place: &PlaceKey,
        number: TicketNumber,
        now: i64,
    ) -> Result<Ticket> {
        check_place(caller, place)?;
        self.write(|tx| {
            let row = load(tx, place, number)?;
            if let Some(withdrawn) = withdraw_assignment(&row.ticket, caller)? {
                set(tx, &row, None, now)?;
                withdraw(tx, &row, &withdrawn.boat, now)?;
            }
            read::one(tx, place, number)
        })
    }
}

/// Writes who the ticket is assigned to, and announces it.
fn set(tx: &Transaction<'_>, row: &Row, to: Option<&Assignment>, now: i64) -> Result<()> {
    tx.prepare_cached(
        "UPDATE tickets SET assigned_boat = ?2, assignment_serial = ?3, updated_at = ?4 WHERE id = ?1",
    )?
    .execute(params![
        row.id.0,
        to.map(|a| a.boat.as_str()),
        to.map(|a| a.serial),
        now
    ])?;
    let body = ChangeBody::TicketAssigned {
        number: row.ticket.number,
        boat_id: to.map(|a| a.boat.clone()),
    };
    changes::record(tx, now, &row.place, &body)
}

fn withdraw(tx: &Transaction<'_>, row: &Row, boat: &BoatId, at: i64) -> Result<()> {
    tx.prepare_cached(
        "INSERT OR REPLACE INTO ticket_withdrawals (ticket_id, boat_id, at) VALUES (?1, ?2, ?3)",
    )?
    .execute(params![row.id.0, boat.as_str(), at])?;
    Ok(())
}

/// Takes back whatever is assigned to a boat, because it closes. A closed ticket keeps what it says.
pub(crate) fn withdraw_all(tx: &Transaction<'_>, boat: &BoatId, now: i64) -> Result<()> {
    let assigned: Vec<(String, u32)> = tx
        .prepare_cached(
            "SELECT place, number FROM tickets WHERE assigned_boat = ?1 AND state <> 'closed' ORDER BY id",
        )?
        .query_map([boat.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (place, number) in assigned {
        let place = PlaceKey::parse(&place).map_err(|_| unreadable("a place"))?;
        let row = load(tx, &place, TicketNumber(number))?;
        set(tx, &row, None, now)?;
    }
    Ok(())
}

fn boat(db: &Connection, id: &BoatId, place: &PlaceKey) -> Result<BoatFacts> {
    let (dock, open, in_place): (String, bool, bool) = db
        .prepare_cached(
            "SELECT d.id, b.closed_at IS NULL AND d.ended_at IS NULL, d.place = ?2
             FROM boats b JOIN docks d ON d.id = b.dock_id WHERE b.id = ?1",
        )?
        .query_row(params![id.as_str(), place.as_str()], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?
        .ok_or_else(|| Refusal::not_found("there is no such boat"))?;
    Ok(BoatFacts {
        id: id.clone(),
        dock: DockId::parse(&dock).map_err(|_| unreadable("a dock"))?,
        open,
        in_place,
    })
}

/// The boat behind the ticket's newest `done`, if a skipper wrote it.
fn last_finished_by(db: &Connection, row: &Row) -> Result<Option<BoatId>> {
    let boat: Option<Option<String>> = db
        .prepare_cached(
            "SELECT a.boat_id FROM posts s LEFT JOIN agents a ON a.id = s.author_agent
             WHERE s.conversation_id = ?1 AND s.change = 'done' ORDER BY s.id DESC LIMIT 1",
        )?
        .query_row([row.conversation], |r| r.get(0))
        .optional()?;
    boat.flatten()
        .map(|raw| BoatId::parse(&raw).map_err(|_| unreadable("a boat")))
        .transpose()
}

fn withdrawn_at(db: &Connection, row: &Row, boat: &BoatId) -> Result<Option<i64>> {
    Ok(db
        .prepare_cached("SELECT at FROM ticket_withdrawals WHERE ticket_id = ?1 AND boat_id = ?2")?
        .query_row(params![row.id.0, boat.as_str()], |r| r.get(0))
        .optional()?)
}
