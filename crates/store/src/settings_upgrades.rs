//! What has to be done once to the person's settings after an upgrade. The settings themselves are not in here.

use crate::{Result, Store, StoreError};
use rusqlite::Connection;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Whether the store is from before each level of a job had a model of its own.
pub(crate) fn job_levels_due(db: &Connection) -> rusqlite::Result<bool> {
    let row = "SELECT EXISTS (SELECT 1 FROM settings_upgrades WHERE what = 'job_levels')";
    db.query_row(row, [], |r| r.get(0))
}

/// For a new store: there are no older settings that it knows of.
pub(crate) fn none(db: &Connection) -> rusqlite::Result<()> {
    db.execute("DELETE FROM settings_upgrades", []).map(drop)
}

/// Says that it was done to the settings of this machine. It is a file of its own, since the settings stay when the
/// store is replaced by an old copy, also when the store was broken or gone by then.
fn job_levels_done_file(store: &Path) -> PathBuf {
    store.with_file_name("job-levels-copied")
}

fn write_done(path: &Path) -> std::io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(
        b"Hopper has copied the model of job_default to the other levels of a Job in settings.json.\n\
          As long as this file is here, it does not do so again.\n",
    )?;
    file.sync_all()
}

impl Store {
    /// Whether the settings are still from a version in which a job of level high or low took what was set for the
    /// default one.
    pub fn job_levels_due(&self) -> Result<bool> {
        let is_done = job_levels_done_file(&self.path).exists();
        Ok(!is_done && self.read(|db| Ok(job_levels_due(db)?))?)
    }

    /// The levels have their own by now, and are never filled again.
    pub fn job_levels_done(&self) -> Result<()> {
        let path = job_levels_done_file(&self.path);
        write_done(&path)
            .map_err(|e| StoreError::Broken(format!("write {}: {e}", path.display())))?;
        self.write(|tx| Ok(none(tx)?))
    }
}
