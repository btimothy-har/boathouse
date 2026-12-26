//! Copies of the store, and putting one back.

use crate::{Result, Store, StoreError, changes, migrate, settings_upgrades};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::ffi::OsString;
use std::fmt::Display;
use std::fs::{self, File, Permissions};
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

fn broken(what: &str, path: &Path, error: impl Display) -> StoreError {
    StoreError::Broken(format!("{what} {}: {error}", path.display()))
}

/// `path` with something added to its name.
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path.as_os_str());
    name.push(suffix);
    PathBuf::from(name)
}

fn remove(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(broken("remove", path, e)),
        _ => Ok(()),
    }
}

fn sync_folder_of(path: &Path) -> Result<()> {
    let folder = match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    File::open(folder)
        .and_then(|folder| folder.sync_all())
        .map_err(|e| broken("sync", folder, e))
}

/// Copies the database `from` to the new file `to`, whole and in one piece. Works while others write to it.
fn copy(from: &Path, to: &Path) -> Result<()> {
    // Without CREATE, so a missing database is an error and not an empty copy.
    let db = Connection::open_with_flags(from, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|e| broken("open", from, e))?;
    db.busy_timeout(std::time::Duration::from_secs(5))?;
    // The file has to exist with its mode before anything is in it. VACUUM accepts an empty one.
    remove(to)?;
    migrate::make_private(to)?;
    let name = to
        .to_str()
        .ok_or_else(|| broken("copy to", to, "the path is not UTF-8"))?;
    db.execute("VACUUM INTO ?1", [name])
        .map_err(|e| broken("copy to", to, e))?;
    File::open(to)
        .and_then(|file| file.sync_all())
        .map_err(|e| broken("sync", to, e))
}

impl Store {
    /// Writes a copy to `to`, which appears only when it is complete. Replaces what is there.
    pub fn back_up(&self, to: &Path) -> Result<()> {
        let staged = beside(to, ".part");
        let done = copy(&self.path, &staged)
            .and_then(|()| fs::rename(&staged, to).map_err(|e| broken("write", to, e)))
            .and_then(|()| sync_folder_of(to));
        if done.is_err() {
            let _ = fs::remove_file(&staged);
        }
        done
    }
}

/// What a restore did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restored {
    /// Where the store that was replaced is now, if there was one.
    pub replaced: Option<PathBuf>,
}

/// Puts the copy `from` in place of the store at `path`. No server may have it open. The store that was there is kept
/// beside it, and stays in place when anything goes wrong.
///
/// Everybody has to sign in again, since a sign-in that has ended since the copy would otherwise come back.
pub fn restore(from: &Path, path: &Path, now: i64) -> Result<Restored> {
    let staged = beside(path, ".restore");
    remove_with_sidecars(&staged)?;
    let done = prepare(from, &staged, path, now).and_then(|()| swap(&staged, path, now));
    if done.is_err() {
        let _ = remove_with_sidecars(&staged);
    }
    done
}

fn remove_with_sidecars(path: &Path) -> Result<()> {
    for suffix in ["", "-wal", "-shm"] {
        remove(&beside(path, suffix))?;
    }
    Ok(())
}

/// Makes `staged` the store that `from` holds, brought up to this version.
fn prepare(from: &Path, staged: &Path, path: &Path, now: i64) -> Result<()> {
    copy(from, staged)?;
    let mut db = migrate::connect(staged)?;
    let state: String = db
        .query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))
        .map_err(|e| broken("check", from, e))?;
    if state != "ok" {
        return Err(broken("check", from, state));
    }
    if migrate::schema_of(&db)? == 0 {
        return Err(broken("restore", from, "it is not a copy of a store"));
    }
    migrate::migrate(&mut db)?;
    // The settings are not in the copy. What was done to them here stays done, however old the copy is.
    if settings_upgrades::job_levels_done_in(path) {
        settings_upgrades::job_levels_done(&db)?;
    }

    // A cursor that a client still holds must not look valid again. Change ids go up by far less than one in a
    // millisecond, so the time is past any that was ever given out, also when the old store cannot be read.
    let next = now.max(changes::newest(&db)?).max(newest_in(path));
    let tx = db.transaction()?;
    tx.execute_batch("DELETE FROM changes; DELETE FROM tokens;")?;
    tx.execute("DELETE FROM sqlite_sequence WHERE name = 'changes'", [])?;
    tx.execute(
        "INSERT INTO sqlite_sequence (name, seq) VALUES ('changes', ?1)",
        [next],
    )?;
    changes::set_pruned_through(&tx, next)?;
    tx.commit()?;
    db.close().map_err(|(_, e)| broken("close", staged, e))?;
    File::open(staged)
        .and_then(|file| file.sync_all())
        .map_err(|e| broken("sync", staged, e))
}

/// The newest change in the store at `path`, or 0 when it cannot say.
fn newest_in(path: &Path) -> i64 {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .and_then(|db| {
            db.query_row(
                "SELECT seq FROM sqlite_sequence WHERE name = 'changes'",
                [],
                |r| r.get(0),
            )
            .optional()
        })
        .ok()
        .flatten()
        .unwrap_or(0)
}

fn swap(staged: &Path, path: &Path, now: i64) -> Result<Restored> {
    let replaced = if path.exists() {
        // Moves what is still in the log into the file. A store too broken for that keeps its log beside it.
        if let Ok(db) = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE) {
            let _ = db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
        }
        let kept = beside(path, &format!(".replaced-{now}"));
        // A second name and not a move: at no moment is there no store at `path`.
        fs::hard_link(path, &kept).map_err(|e| broken("keep the old store as", &kept, e))?;
        for suffix in ["-wal", "-shm"] {
            let sidecar = beside(path, suffix);
            if sidecar.exists() {
                fs::rename(&sidecar, beside(&kept, suffix))
                    .map_err(|e| broken("keep", &sidecar, e))?;
            }
        }
        fs::set_permissions(&kept, Permissions::from_mode(0o600))
            .map_err(|e| broken("protect", &kept, e))?;
        Some(kept)
    } else {
        None
    };
    fs::rename(staged, path).map_err(|e| broken("put in place", path, e))?;
    sync_folder_of(path)?;
    Ok(Restored { replaced })
}
