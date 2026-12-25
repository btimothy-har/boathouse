use super::RowId;
use crate::{Result, Store, unreadable, worksites};
use hopper_domain::tickets::{LabelColour, check_worksite};
use hopper_domain::{Caller, WorksiteKey};
use hopper_protocol::TicketLabel;
use rusqlite::{Transaction, params};

impl Store {
    /// The worksite's labels by name. A label nobody uses any more keeps its colour and stays.
    pub fn labels(&self, caller: &Caller, worksite: &WorksiteKey) -> Result<Vec<TicketLabel>> {
        check_worksite(caller, worksite)?;
        self.read(|db| {
            worksites::check_exists(db, worksite)?;
            let mut query = db.prepare_cached(
                "SELECT name, colour FROM labels WHERE worksite = ?1 ORDER BY name",
            )?;
            let rows = query.query_map([worksite.as_str()], |r| {
                Ok((r.get(0)?, r.get::<_, String>(1)?))
            })?;
            rows.map(|row| {
                let (name, colour) = row?;
                let colour = LabelColour::parse(&colour).ok_or_else(|| unreadable("a colour"))?;
                Ok(TicketLabel { name, colour })
            })
            .collect()
        })
    }
}

/// Gives a ticket exactly these labels. A new label takes its colour from one byte of `random`.
pub(super) fn set(
    tx: &Transaction<'_>,
    worksite: &WorksiteKey,
    id: RowId,
    names: &[String],
    random: u64,
) -> Result<()> {
    tx.execute("DELETE FROM ticket_labels WHERE ticket_id = ?1", [id.0])?;
    let mut know = tx.prepare_cached(
        "INSERT INTO labels (worksite, name, colour) VALUES (?1, ?2, ?3) ON CONFLICT DO NOTHING",
    )?;
    let mut insert =
        tx.prepare_cached("INSERT INTO ticket_labels (ticket_id, name) VALUES (?1, ?2)")?;
    let bytes = random.to_le_bytes();
    for (name, byte) in names.iter().zip(bytes.iter().cycle()) {
        know.execute(params![
            worksite.as_str(),
            name,
            LabelColour::pick(*byte).as_str()
        ])?;
        insert.execute(params![id.0, name])?;
    }
    Ok(())
}
