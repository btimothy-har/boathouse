//! What Boathouse and its agents made in the repositories of a person, and who used it last. No client is shown this,
//! so nothing is announced.

use crate::{Result, Store, unreadable};
use boathouse_domain::leftovers::{Change, Thing, Touch};
use rusqlite::{Row, params};

/// Something that Boathouse or an agent made and that was there when git was last asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leftover {
    pub repository: String,
    pub thing: Thing,
    pub made_at: i64,
    pub touched_at: i64,
    /// It belongs to an open boat, or it is a worktree and the session that used it last still runs.
    pub in_use: bool,
}

fn words(thing: &Thing) -> (&'static str, &str) {
    match thing {
        Thing::Branch(name) => ("branch", name),
        Thing::Worktree(path) => ("worktree", path),
        Thing::Kept(name) => ("kept", name),
    }
}

fn read(r: &Row<'_>) -> rusqlite::Result<(String, String, Leftover)> {
    let leftover = Leftover {
        repository: r.get(0)?,
        thing: Thing::Kept(String::new()),
        made_at: r.get(3)?,
        touched_at: r.get(4)?,
        in_use: r.get(5)?,
    };
    Ok((r.get(1)?, r.get(2)?, leftover))
}

impl Store {
    /// Writes down what happened, oldest first. A touch of something that nobody of ours made is passed over.
    pub fn touched(&self, touches: &[Touch]) -> Result<()> {
        self.write(|tx| {
            // After a restore the store may not know a session or a boat that a hook names.
            let mut made = tx.prepare_cached(
                "INSERT INTO leftovers (repository, kind, name, boat_id, session_id, made_at, touched_at)
                 VALUES (?1, ?2, ?3, (SELECT id FROM boats WHERE id = ?4),
                         (SELECT id FROM sessions WHERE id = ?5), ?6, ?6)
                 ON CONFLICT DO UPDATE SET boat_id = excluded.boat_id, session_id = excluded.session_id,
                     made_at = excluded.made_at, touched_at = excluded.touched_at",
            )?;
            let mut used = tx.prepare_cached(
                "UPDATE leftovers SET boat_id = COALESCE((SELECT id FROM boats WHERE id = ?4), boat_id),
                     session_id = COALESCE((SELECT id FROM sessions WHERE id = ?5), session_id),
                     touched_at = MAX(touched_at, ?6)
                 WHERE repository = ?1 AND kind = ?2 AND name = ?3",
            )?;
            let mut gone = tx.prepare_cached(
                "DELETE FROM leftovers WHERE repository = ?1 AND kind = ?2 AND name = ?3",
            )?;
            for touch in touches {
                let (kind, name) = words(&touch.thing);
                let boat = touch.boat.as_ref().map(|id| id.as_str());
                let session = touch.session.as_ref().map(|id| id.as_str());
                let who = params![touch.repository, kind, name, boat, session, touch.at];
                match touch.change {
                    Change::Made => made.execute(who)?,
                    Change::Touched => used.execute(who)?,
                    Change::Gone => gone.execute(params![touch.repository, kind, name])?,
                };
            }
            Ok(())
        })
    }

    /// All of it by repository. Worktrees come first, since they hold branches.
    pub fn leftovers(&self) -> Result<Vec<Leftover>> {
        self.read(|db| {
            let mut query = db.prepare_cached(
                "SELECT l.repository, l.kind, l.name, l.made_at, l.touched_at,
                     EXISTS (SELECT 1 FROM boats b JOIN docks d ON d.id = b.dock_id
                             WHERE b.closed_at IS NULL AND d.ended_at IS NULL
                               AND ((l.kind = 'worktree' AND b.copy_path = l.name)
                                 OR (l.kind = 'branch' AND b.copy_branch = l.name)))
                     OR (l.kind = 'worktree' AND EXISTS (
                         SELECT 1 FROM sessions s WHERE s.id = l.session_id AND s.ended_at IS NULL))
                 FROM leftovers l ORDER BY l.repository, l.kind DESC, l.name",
            )?;
            let rows = query.query_map([], read)?;
            rows.map(|row| {
                let (kind, name, mut leftover) = row?;
                leftover.thing = match kind.as_str() {
                    "branch" => Thing::Branch(name),
                    "worktree" => Thing::Worktree(name),
                    "kept" => Thing::Kept(name),
                    _ => return Err(unreadable("a leftover")),
                };
                Ok(leftover)
            })
            .collect()
        })
    }
}
