use super::file::{checked_waits, family, set_waits};
use super::{Row, labels, load, no_ticket, read, row_id};
use crate::{Result, Store, changes};
use hopper_domain::tickets::{self, TicketNumber, check_new_parent, may_edit};
use hopper_domain::{Caller, WorksiteKey};
use hopper_protocol::{ChangeBody, EditTicket, TicketDetail};
use rusqlite::{Connection, params};

impl Store {
    /// Changes a ticket's own words, or what stands around it. An edit that changes nothing records nothing.
    pub fn edit_ticket(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        number: TicketNumber,
        wanted: &EditTicket,
        random: u64,
        now: i64,
    ) -> Result<TicketDetail> {
        let only_labels = wanted.title.is_none()
            && wanted.body.is_none()
            && wanted.parent.is_none()
            && wanted.waits_for.is_none();
        may_edit(caller, worksite, only_labels)?;
        let title = wanted.title.as_deref().map(tickets::title).transpose()?;
        let body = wanted.body.as_deref().map(tickets::body).transpose()?;
        let names = wanted.labels.as_deref().map(tickets::labels).transpose()?;
        self.write(|tx| {
            let row = load(tx, worksite, number)?;
            let id = row.id.0;
            let mut changed = false;
            for (column, value) in [("title", &title), ("body", &body)] {
                if let Some(value) = value {
                    let sql = format!(
                        "UPDATE tickets SET {column} = ?2 WHERE id = ?1 AND {column} <> ?2"
                    );
                    changed |= tx.prepare_cached(&sql)?.execute(params![id, value])? > 0;
                }
            }
            if let Some(parent) = wanted.parent
                && parent != row.parent
            {
                let parent = match parent {
                    None => None,
                    Some(parent) => {
                        let above = load(tx, worksite, parent)?;
                        check_new_parent(&family(tx, &row)?, &family(tx, &above)?)?;
                        Some(
                            row_id(tx, worksite, parent)?
                                .ok_or_else(|| no_ticket(parent))?
                                .0,
                        )
                    }
                };
                tx.execute(
                    "UPDATE tickets SET parent = ?2 WHERE id = ?1",
                    params![id, parent],
                )?;
                changed = true;
            }
            if let Some(waits) = &wanted.waits_for {
                let waits = checked_waits(tx, worksite, Some(number), waits)?;
                if waits != waits_of(tx, &row)? {
                    set_waits(tx, worksite, row.id, &waits)?;
                    changed = true;
                }
            }
            if let Some(names) = &names
                && *names != labels_of(tx, &row)?
            {
                labels::set(tx, worksite, row.id, names, random)?;
                changed = true;
            }
            if changed {
                row.touch(tx, now)?;
                changes::record(tx, now, worksite, &ChangeBody::TicketEdited { number })?;
            }
            read::detail(tx, worksite, number)
        })
    }
}

fn waits_of(db: &Connection, row: &Row) -> Result<Vec<TicketNumber>> {
    Ok(db
        .prepare_cached(
            "SELECT t.number FROM ticket_waits w JOIN tickets t ON t.id = w.waits_for
             WHERE w.ticket_id = ?1 ORDER BY t.number",
        )?
        .query_map([row.id.0], |r| r.get(0).map(TicketNumber))?
        .collect::<rusqlite::Result<_>>()?)
}

fn labels_of(db: &Connection, row: &Row) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached("SELECT name FROM ticket_labels WHERE ticket_id = ?1 ORDER BY name")?
        .query_map([row.id.0], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}
