use super::{Row, RowId, labels, load, no_ticket, read, row_id};
use crate::{Result, Store, changes, conversations, people, places};
use boathouse_domain::deliveries::Origin;
use boathouse_domain::tickets::{
    Family, NewTicket, Standing, TicketNumber, UpdateKind, check_place, parent_for_new, waits_for,
};
use boathouse_domain::{Caller, PlaceKey, Refusal, conversations::key};
use boathouse_protocol::{ChangeBody, FileTicket, Ticket};
use rusqlite::{Connection, Transaction, params};
use std::collections::BTreeSet;

impl Store {
    /// Files a ticket as `new`. `random` picks the colours of labels nobody used before.
    pub fn file_ticket(
        &self,
        caller: &Caller,
        wanted: &FileTicket,
        random: u64,
        now: i64,
    ) -> Result<Ticket> {
        check_place(caller, &wanted.place)?;
        let words = NewTicket::new(&wanted.title, &wanted.body, &wanted.labels)?;
        let key = wanted.key.as_deref().map(key).transpose()?;
        let place = &wanted.place;
        self.write(|tx| {
            places::check_exists(tx, place)?;
            let author = caller.as_actor();
            if let Some(key) = &key
                && let Some(number) = filed_with(tx, place, &author, key)?
            {
                return read::one(tx, place, number);
            }
            let parent = match wanted.parent {
                Some(named) => {
                    let named = family(tx, &load(tx, place, named)?)?;
                    let above = named
                        .parent
                        .map(|above| family(tx, &load(tx, place, above)?))
                        .transpose()?;
                    let parent = parent_for_new(&named, above.as_ref())?;
                    Some(row_id(tx, place, parent)?.ok_or_else(|| no_ticket(parent))?)
                }
                None => None,
            };
            let waits = checked_waits(tx, place, None, &wanted.waits_for)?;

            let number: u32 = tx.query_row(
                "UPDATE places SET last_ticket = last_ticket + 1 WHERE key = ?1 RETURNING last_ticket",
                [place.as_str()],
                |r| r.get(0),
            )?;
            let number = TicketNumber(number);
            let (kind, agent) = people::columns(&author);
            tx.execute(
                "INSERT INTO tickets
                    (place, number, title, body, state, parent, author_kind, author_agent, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, 'new', ?5, ?6, ?7, ?8, ?8)",
                params![
                    place.as_str(),
                    number.0,
                    words.title,
                    words.body,
                    parent.map(|p| p.0),
                    kind,
                    agent,
                    now
                ],
            )?;
            let id = RowId(tx.last_insert_rowid());
            set_waits(tx, place, id, &waits)?;
            labels::set(tx, place, id, &words.labels, random)?;
            conversations::open_for_ticket(tx, place, id.0, now)?;
            changes::record(tx, now, place, &ChangeBody::TicketFiled { number })?;
            let filed = conversations::NewPost {
                text: "",
                change: Some(UpdateKind::Filed),
                key: key.as_deref(),
                origin: Origin::Written,
                audience: conversations::Audience::default(),
            };
            load(tx, place, number)?.say(tx, &author, &filed, now)?;
            read::one(tx, place, number)
        })
    }
}

/// The ticket this author filed here with `key`. Refused when the key was used for anything else.
fn filed_with(
    db: &Connection,
    place: &PlaceKey,
    author: &boathouse_domain::Actor,
    key: &str,
) -> Result<Option<TicketNumber>> {
    let Some(used) = conversations::find_key(db, key)? else {
        return Ok(None);
    };
    match used.ticket {
        Some(number)
            if used.change == Some(UpdateKind::Filed)
                && used.place == *place
                && used.author == *author =>
        {
            Ok(Some(number))
        }
        _ => Err(conversations::key_taken().into()),
    }
}

/// Where a ticket stands among others, for the rules about parents.
pub(super) fn family(db: &Connection, row: &Row) -> Result<Family> {
    let has_children = db
        .prepare_cached("SELECT EXISTS (SELECT 1 FROM tickets WHERE parent = ?1)")?
        .query_row([row.id.0], |r| r.get(0))?;
    Ok(Family {
        number: row.ticket.number,
        parent: row.parent,
        has_children,
        closed: matches!(row.ticket.standing, Standing::Closed(_)),
    })
}

pub(super) fn checked_waits(
    db: &Connection,
    place: &PlaceKey,
    own: Option<TicketNumber>,
    wanted: &[TicketNumber],
) -> Result<Vec<TicketNumber>> {
    let mut known = BTreeSet::new();
    for number in wanted.iter().copied().collect::<BTreeSet<_>>() {
        if row_id(db, place, number)?.is_some() {
            known.insert(number);
        }
    }
    Ok(waits_for(own, wanted, |number| known.contains(&number))?)
}

pub(super) fn set_waits(
    tx: &Transaction<'_>,
    place: &PlaceKey,
    id: RowId,
    waits: &[TicketNumber],
) -> Result<()> {
    tx.execute("DELETE FROM ticket_waits WHERE ticket_id = ?1", [id.0])?;
    let mut insert =
        tx.prepare_cached("INSERT INTO ticket_waits (ticket_id, waits_for) VALUES (?1, ?2)")?;
    for number in waits {
        let other = row_id(tx, place, *number)?
            .ok_or_else(|| Refusal::invalid(format!("there is no ticket {number}")))?;
        insert.execute([id.0, other.0])?;
    }
    Ok(())
}
