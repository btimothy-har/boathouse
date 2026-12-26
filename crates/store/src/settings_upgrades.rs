//! What has to be done once to the person's settings after an upgrade. The settings themselves are not in here.

use crate::{Result, Store, StoreError};
use rusqlite::{Connection, OptionalExtension};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Of a store from before each level of a job had a model of its own: when that version last wrote something in it.
pub(crate) fn job_levels_from(db: &Connection) -> rusqlite::Result<Option<i64>> {
    let row = "SELECT last_used FROM settings_upgrades WHERE what = 'job_levels'";
    db.query_row(row, [], |r| r.get(0)).optional()
}

/// For a new store: there are no older settings that it knows of.
pub(crate) fn none(db: &Connection) -> rusqlite::Result<()> {
    db.execute("DELETE FROM settings_upgrades", []).map(drop)
}

/// Says when it was done to the settings of this machine. It is a file of its own beside the store, since the settings
/// stay when the store is replaced by an old copy, also when the store was broken or gone by then. Whoever takes an
/// upgrade back has to take this back too.
pub fn job_levels_done_file(store: &Path) -> PathBuf {
    store.with_file_name("job-levels-copied")
}

fn done_at(path: &Path) -> Option<i64> {
    std::fs::read_to_string(path)
        .ok()?
        .lines()
        .next()?
        .parse()
        .ok()
}

fn write_done(path: &Path, now: i64) -> std::io::Result<()> {
    let mut file = File::create(path)?;
    writeln!(
        file,
        "{now}\nThat is when Hopper copied the model of job_default to the other levels of a Job in settings.json.\n\
         As long as this file is here, it does not do so again."
    )?;
    file.sync_all()
}

impl Store {
    /// Whether the settings are still from a version in which a job of level high or low took what was set for the
    /// default one. That it was done before does not count when that version was used again since.
    pub fn job_levels_due(&self) -> Result<bool> {
        let Some(last_used) = self.read(|db| Ok(job_levels_from(db)?))? else {
            return Ok(false);
        };
        Ok(done_at(&job_levels_done_file(&self.path)).is_none_or(|done| done < last_used))
    }

    /// The levels have their own by now, and are never filled again.
    pub fn job_levels_done(&self, now: i64) -> Result<()> {
        let path = job_levels_done_file(&self.path);
        write_done(&path, now)
            .map_err(|e| StoreError::Broken(format!("write {}: {e}", path.display())))?;
        self.write(|tx| Ok(none(tx)?))
    }
}
