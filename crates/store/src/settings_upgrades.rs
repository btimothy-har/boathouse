//! What has to be done once to the person's settings after an upgrade. The settings themselves are not in here.

use crate::{Result, Store};
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

fn job_levels_are(db: &Connection, state: &str) -> rusqlite::Result<bool> {
    db.query_row(
        "SELECT EXISTS (SELECT 1 FROM settings_upgrades WHERE what = 'job_levels' AND state = ?1)",
        [state],
        |r| r.get(0),
    )
}

/// Whether what is set for a job of the default level still has to be copied to the levels without their own.
pub(crate) fn job_levels_due(db: &Connection) -> rusqlite::Result<bool> {
    job_levels_are(db, "due")
}

pub(crate) fn job_levels_done(db: &Connection) -> rusqlite::Result<()> {
    let done =
        "INSERT OR REPLACE INTO settings_upgrades (what, state) VALUES ('job_levels', 'done')";
    db.execute(done, []).map(drop)
}

/// For a new store: there are no older settings that it knows of.
pub(crate) fn none(db: &Connection) -> rusqlite::Result<()> {
    db.execute("DELETE FROM settings_upgrades", []).map(drop)
}

/// Whether it was done with the store at `path`. It was not with one that began new, or that cannot say.
pub(crate) fn job_levels_done_in(path: &Path) -> bool {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .and_then(|db| job_levels_are(&db, "done"))
        .unwrap_or(false)
}

impl Store {
    /// Whether the settings are still from a version in which a job of level high or low took what was set for the
    /// default one.
    pub fn job_levels_due(&self) -> Result<bool> {
        self.read(|db| Ok(job_levels_due(db)?))
    }

    /// The levels have their own by now, and are never filled again.
    pub fn job_levels_done(&self) -> Result<()> {
        self.write(|tx| Ok(job_levels_done(tx)?))
    }
}
