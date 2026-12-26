//! What is still to be done once to the person's settings after an upgrade. The settings themselves are not in here.

use crate::{Result, Store};
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

/// Whether what is set for a job of the default level still has to be copied to the levels without their own.
pub(crate) fn job_levels(db: &Connection) -> rusqlite::Result<bool> {
    db.query_row(
        "SELECT EXISTS (SELECT 1 FROM settings_due WHERE what = 'job_levels')",
        [],
        |r| r.get(0),
    )
}

pub(crate) fn clear(db: &Connection) -> rusqlite::Result<()> {
    db.execute("DELETE FROM settings_due", []).map(drop)
}

/// Whether the store at `path` has it all behind it. One that cannot say, or is older than the question, has not.
pub(crate) fn is_over_in(path: &Path) -> bool {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .and_then(|db| job_levels(&db))
        .is_ok_and(|due| !due)
}

impl Store {
    /// Whether the settings are still from a version in which a job of level high or low took what was set for the
    /// default one.
    pub fn job_levels_due(&self) -> Result<bool> {
        self.read(|db| Ok(job_levels(db)?))
    }

    /// The levels have their own by now, and are never filled again.
    pub fn job_levels_done(&self) -> Result<()> {
        self.write(|tx| Ok(clear(tx)?))
    }
}
