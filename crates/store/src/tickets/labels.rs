use super::RowId;
use crate::{Result, Store, places, unreadable};
use boathouse_domain::tickets::{LabelColour, check_place};
use boathouse_domain::{Caller, PlaceKey};
use boathouse_protocol::LabelInUse;
use rusqlite::{Transaction, params};

impl Store {
    /// The place's labels by name. A label nobody uses any more keeps its colour and stays.
    pub fn labels(&self, caller: &Caller, place: &PlaceKey) -> Result<Vec<LabelInUse>> {
        check_place(caller, place)?;
        self.read(|db| {
            places::check_exists(db, place)?;
            let mut query = db.prepare_cached(
                "SELECT l.name, l.colour,
                    (SELECT COUNT(*) FROM ticket_labels tl JOIN tickets t ON t.id = tl.ticket_id
                     WHERE tl.name = l.name AND t.place = l.place AND t.state <> 'closed')
                 FROM labels l WHERE l.place = ?1 ORDER BY l.name",
            )?;
            let rows = query.query_map([place.as_str()], |r| {
                Ok((r.get(0)?, r.get::<_, String>(1)?, r.get(2)?))
            })?;
            rows.map(|row| {
                let (name, colour, open) = row?;
                let colour = LabelColour::parse(&colour).ok_or_else(|| unreadable("a colour"))?;
                Ok(LabelInUse { name, colour, open })
            })
            .collect()
        })
    }
}

/// Gives a ticket exactly these labels. A new label takes its colour from one byte of `random`.
pub(super) fn set(
    tx: &Transaction<'_>,
    place: &PlaceKey,
    id: RowId,
    names: &[String],
    random: u64,
) -> Result<()> {
    tx.execute("DELETE FROM ticket_labels WHERE ticket_id = ?1", [id.0])?;
    let mut know = tx.prepare_cached(
        "INSERT INTO labels (place, name, colour) VALUES (?1, ?2, ?3) ON CONFLICT DO NOTHING",
    )?;
    let mut insert =
        tx.prepare_cached("INSERT INTO ticket_labels (ticket_id, name) VALUES (?1, ?2)")?;
    let bytes = random.to_le_bytes();
    for (name, byte) in names.iter().zip(bytes.iter().cycle()) {
        know.execute(params![
            place.as_str(),
            name,
            LabelColour::pick(*byte).as_str()
        ])?;
        insert.execute(params![id.0, name])?;
    }
    Ok(())
}
