use crate::{Result, Store, changes, conversations, unreadable};
use boathouse_domain::conversations::GENERAL;
use boathouse_domain::{Caller, PlaceKey, Refusal, printable_line};
use boathouse_protocol::{AddPlace, ChangeBody, Place};
use rusqlite::{Connection, OptionalExtension, Row, params};

const PLACE: &str = "
SELECT p.key, p.label, p.added_at,
    (SELECT COUNT(*) FROM tickets t WHERE t.place = p.key AND t.state <> 'closed'),
    (SELECT COUNT(*) FROM conversations c JOIN posts s ON s.conversation_id = c.id
     WHERE c.place = p.key AND c.archived_at IS NULL AND s.id > c.read_through AND s.author_kind <> 'human')
FROM places p";

const MAX_LABEL: usize = 60;

fn row(r: &Row<'_>) -> rusqlite::Result<(String, String, i64, u32, u32)> {
    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
}

fn place(
    (key, label, added_at, open_tickets, unread): (String, String, i64, u32, u32),
) -> Result<Place> {
    Ok(Place {
        key: PlaceKey::parse(&key).map_err(|_| unreadable("a place"))?,
        label,
        added_at,
        open_tickets,
        unread,
    })
}

pub(crate) fn find(db: &Connection, key: &PlaceKey) -> Result<Option<Place>> {
    db.prepare_cached(&format!("{PLACE} WHERE p.key = ?1"))?
        .query_row([key.as_str()], row)
        .optional()?
        .map(place)
        .transpose()
}

/// Refuses a place nobody has added.
pub(crate) fn check_exists(db: &Connection, key: &PlaceKey) -> Result<()> {
    let known: bool = db
        .prepare_cached("SELECT EXISTS (SELECT 1 FROM places WHERE key = ?1)")?
        .query_row([key.as_str()], |r| r.get(0))?;
    if !known {
        return Err(Refusal::not_found("there is no such place: add it first").into());
    }
    Ok(())
}

impl Store {
    pub fn places(&self) -> Result<Vec<Place>> {
        self.read(|db| {
            db.prepare_cached(&format!("{PLACE} ORDER BY p.label COLLATE NOCASE, p.key"))?
                .query_map([], row)?
                .map(|r| place(r?))
                .collect()
        })
    }

    /// Adds a place with its general channel. Adding it again answers with the place as it is.
    pub fn add_place(&self, caller: &Caller, wanted: &AddPlace, now: i64) -> Result<Place> {
        if *caller != Caller::Human {
            return Err(Refusal::forbidden("only the person may add a place").into());
        }
        let label = match wanted.label.as_deref().map(str::trim) {
            None | Some("") => printable_line(wanted.key.folder_name()),
            Some(label) => printable_line(label),
        };
        if label.chars().count() > MAX_LABEL {
            return Err(Refusal::invalid(format!(
                "a place's name is at most {MAX_LABEL} characters"
            ))
            .into());
        }
        self.write(|tx| {
            if let Some(place) = find(tx, &wanted.key)? {
                return Ok(place);
            }
            tx.execute(
                "INSERT INTO places (key, label, added_at) VALUES (?1, ?2, ?3)",
                params![wanted.key.as_str(), label, now],
            )?;
            conversations::open_channel(tx, &wanted.key, GENERAL, now)?;
            changes::record(tx, now, &wanted.key, &ChangeBody::PlaceAdded)?;
            find(tx, &wanted.key)?.ok_or_else(|| unreadable("a place"))
        })
    }
}
