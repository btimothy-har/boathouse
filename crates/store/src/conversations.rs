use crate::Result;
use boathouse_domain::PlaceKey;
use rusqlite::{Transaction, params};

pub(crate) fn open_channel(
    tx: &Transaction<'_>,
    place: &PlaceKey,
    name: &str,
    now: i64,
) -> Result<i64> {
    tx.execute(
        "INSERT INTO conversations (place, channel, created_at) VALUES (?1, ?2, ?3)",
        params![place.as_str(), name, now],
    )?;
    Ok(tx.last_insert_rowid())
}
