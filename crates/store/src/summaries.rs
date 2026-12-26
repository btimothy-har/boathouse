//! The running summaries of channels.

use crate::conversations::posts_before;
use crate::{Result, Store, stored, unreadable};
use hopper_domain::WorksiteKey;
use hopper_domain::summaries::to_fold;
use hopper_protocol::Post;
use rusqlite::{Connection, OptionalExtension, params};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// The newest post that is in it.
    pub through: i64,
    pub text: String,
}

/// Posts of a channel that are to be folded into its summary now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueFold {
    pub conversation: i64,
    pub worksite: WorksiteKey,
    pub channel: String,
    pub summary: Option<Summary>,
    /// Oldest first, and never empty.
    pub posts: Vec<Post>,
}

impl DueFold {
    fn through(&self) -> i64 {
        self.posts.last().map_or(0, |post| post.id)
    }
}

pub(crate) fn of(db: &Connection, conversation: i64) -> Result<Option<Summary>> {
    let found = db
        .prepare_cached("SELECT through, text FROM summaries WHERE conversation_id = ?1")?
        .query_row([conversation], |r| {
            Ok(Summary {
                through: r.get(0)?,
                text: r.get(1)?,
            })
        })
        .optional()?;
    Ok(found)
}

/// Each post that the summary does not have yet, oldest first: its id and how many characters it has.
pub(crate) fn not_in(
    db: &Connection,
    conversation: i64,
    summary: Option<&Summary>,
) -> Result<Vec<(i64, usize)>> {
    let through = summary.map_or(0, |summary| summary.through);
    let mut query = db.prepare_cached(
        "SELECT id, length(text) FROM posts WHERE conversation_id = ?1 AND id > ?2 ORDER BY id",
    )?;
    let rows = query.query_map(params![conversation, through], |r| {
        Ok((r.get(0)?, r.get::<_, i64>(1)?))
    })?;
    rows.map(|row| {
        let (id, chars) = row?;
        let chars = usize::try_from(chars).map_err(|_| unreadable("a post"))?;
        Ok((id, chars))
    })
    .collect()
}

impl Store {
    /// The first open channel with posts to fold, without those in `skipped`.
    pub fn due_fold(&self, skipped: &[i64]) -> Result<Option<DueFold>> {
        self.read(|db| {
            let channels: Vec<(i64, String, String)> = db
                .prepare_cached(
                    "SELECT id, worksite, channel FROM conversations
                     WHERE channel IS NOT NULL AND archived_at IS NULL ORDER BY id",
                )?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<_>>()?;
            for (conversation, worksite, channel) in channels {
                if skipped.contains(&conversation) {
                    continue;
                }
                let summary = of(db, conversation)?;
                let left = not_in(db, conversation, summary.as_ref())?;
                let lengths: Vec<usize> = left.iter().map(|(_, chars)| *chars).collect();
                let fold = to_fold(&lengths);
                if let Some((newest, _)) = left[..fold].last() {
                    return Ok(Some(DueFold {
                        conversation,
                        worksite: stored::worksite_key(&worksite)?,
                        channel,
                        summary,
                        posts: posts_before(db, conversation, newest + 1, fold)?,
                    }));
                }
            }
            Ok(None)
        })
    }

    /// The summaries of a worksite's open channels, by the name of the channel, with the newest post first.
    pub fn summaries(&self, worksite: &WorksiteKey) -> Result<Vec<(String, Summary)>> {
        self.read(|db| {
            let found = db
                .prepare_cached(
                    "SELECT c.channel, m.through, m.text FROM summaries m JOIN conversations c ON c.id = m.conversation_id
                     WHERE c.worksite = ?1 AND c.archived_at IS NULL
                     ORDER BY (SELECT MAX(s.id) FROM posts s WHERE s.conversation_id = c.id) DESC",
                )?
                .query_map([worksite.as_str()], |r| {
                    let (through, text) = (r.get(1)?, r.get(2)?);
                    Ok((r.get(0)?, Summary { through, text }))
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(found)
        })
    }

    /// Puts a new summary in the place of the one that it was made from. It is for foremen alone, who read it when
    /// they read the channel, so the feed says nothing of it.
    pub fn fold(&self, due: &DueFold, text: &str, now: i64) -> Result<()> {
        self.write(|tx| {
            tx.prepare_cached(
                "INSERT INTO summaries (conversation_id, through, text, written_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (conversation_id) DO UPDATE
                     SET through = excluded.through, text = excluded.text, written_at = excluded.written_at
                     WHERE through = ?5",
            )?
            .execute(params![
                due.conversation,
                due.through(),
                text,
                now,
                due.summary.as_ref().map(|summary| summary.through),
            ])?;
            Ok(())
        })
    }
}
