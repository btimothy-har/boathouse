//! Conversations and their posts. A ticket's changes are posts too, so one id sequence orders everything.

mod read;
mod say;

pub(crate) use read::{asked_in, by_id, holder, update_kind};
pub(crate) use say::{Audience, NewPost, find_key, key_taken, say};

use crate::{Result, Store, changes, deliveries, fleet, news, places};
use boathouse_domain::conversations::{
    self as rules, Topic, channel_name, check_may_archive, check_takes_posts, may_ask,
    may_change_channels, may_mark_read, may_take_part, page,
};
use boathouse_domain::deliveries::{News, Origin, Way};
use boathouse_domain::{AgentId, Caller, PlaceKey, Refusal};
use boathouse_protocol::{
    ChangeBody, Conversation, ConversationKind, OpenAsk, OpenChannel, Post, PostsResponse,
    WritePost,
};
use read::{OPEN_ASKS, find, post, posts, select, topic};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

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

pub(crate) fn open_for_ticket(
    tx: &Transaction<'_>,
    place: &PlaceKey,
    ticket: i64,
    now: i64,
) -> Result<()> {
    tx.execute(
        "INSERT INTO conversations (place, ticket_id, created_at) VALUES (?1, ?2, ?3)",
        params![place.as_str(), ticket, now],
    )?;
    Ok(())
}

pub(crate) fn open_direct_line(
    tx: &Transaction<'_>,
    place: &PlaceKey,
    agent: &AgentId,
    now: i64,
) -> Result<()> {
    tx.execute(
        "INSERT INTO conversations (place, agent_id, created_at) VALUES (?1, ?2, ?3)",
        params![place.as_str(), agent.as_str(), now],
    )?;
    Ok(())
}

/// Puts before a dockmaster what the person wrote in its place's channels and no dockmaster there has read. What one of
/// them was typed at its terminal, it has read: that answers an ask, and was for nobody else.
pub(crate) fn catch_up(
    tx: &Transaction<'_>,
    place: &PlaceKey,
    dockmaster: &AgentId,
    now: i64,
) -> Result<()> {
    let theirs = "FROM posts s JOIN conversations c ON c.id = s.conversation_id
         WHERE c.place = ?1 AND c.channel IS NOT NULL AND c.archived_at IS NULL AND s.author_kind = 'human'";
    let of_the_place = "SELECT a.id FROM agents a JOIN docks d ON d.id = a.dock_id
         WHERE d.place = ?1 AND a.kind = 'dockmaster'";
    let left: Vec<i64> = tx
        .prepare_cached(&format!(
            "UPDATE deliveries SET agent_id = ?2
             WHERE taken_at IS NULL AND agent_id <> ?2 AND agent_id IN ({of_the_place})
               AND post_id IN (SELECT s.id {theirs})
             RETURNING post_id"
        ))?
        .query_map(params![place.as_str(), dockmaster.as_str()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let unheard: Vec<i64> = tx
        .prepare_cached(&format!(
            "SELECT s.id {theirs}
               AND NOT EXISTS (SELECT 1 FROM deliveries x WHERE x.post_id = s.id AND x.agent_id IN ({of_the_place}))
               AND NOT EXISTS (SELECT 1 FROM posts q WHERE q.answered_by = s.id)
             ORDER BY s.id"
        ))?
        .query_map([place.as_str()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for post in &unheard {
        news::deliver(tx, *post, dockmaster, Way::Counted(News::Person))?;
    }
    left.iter()
        .chain(&unheard)
        .try_for_each(|post| deliveries::announce(tx, *post, now))
}

pub(crate) fn direct_line(db: &Connection, agent: &AgentId) -> Result<i64> {
    Ok(db
        .prepare_cached("SELECT id FROM conversations WHERE agent_id = ?1")?
        .query_row([agent.as_str()], |r| r.get(0))?)
}

impl Store {
    /// Channels by name, then direct lines and tickets with the newest post first. A closed ticket, or the line to an
    /// agent whose work was closed, is listed only while it has something unread, and an archived channel only when
    /// `archived` asks for it.
    pub fn conversations(
        &self,
        caller: &Caller,
        place: Option<&PlaceKey>,
        archived: bool,
    ) -> Result<Vec<Conversation>> {
        self.read(|db| {
            if let Some(place) = place {
                may_take_part(caller, place, Topic::Ticket)?;
                places::check_exists(db, place)?;
            }
            let mut found = select(
                db,
                "WHERE (?1 IS NULL OR c.place = ?1) AND (?2 OR c.archived_at IS NULL)
                   AND (t.state IS NULL OR t.state <> 'closed' OR unread > 0)
                   AND (c.agent_id IS NULL OR unread > 0 OR EXISTS (
                       SELECT 1 FROM agents a JOIN docks d ON d.id = a.dock_id LEFT JOIN boats b ON b.id = a.boat_id
                       WHERE a.id = c.agent_id AND d.ended_at IS NULL AND b.closed_at IS NULL))
                 ORDER BY c.channel IS NULL, c.channel, c.agent_id IS NULL, newest DESC, c.place, c.id",
                params![place.map(PlaceKey::as_str), archived],
            )?;
            found.retain(|c| may_take_part(caller, &c.place, topic(c)).is_ok());
            Ok(found)
        })
    }

    /// Opens a channel. Opening one that is open answers with it.
    pub fn open_channel(
        &self,
        caller: &Caller,
        wanted: &OpenChannel,
        now: i64,
    ) -> Result<Conversation> {
        may_change_channels(caller)?;
        let name = channel_name(&wanted.name)?;
        self.write(|tx| {
            places::check_exists(tx, &wanted.place)?;
            let known = select(
                tx,
                "WHERE c.place = ?1 AND c.channel = ?2",
                params![wanted.place.as_str(), name],
            )?
            .pop();
            match known {
                Some(Conversation {
                    about:
                        ConversationKind::Channel {
                            archived_at: Some(_),
                            ..
                        },
                    ..
                }) => Err(Refusal::conflict(
                    "there is an archived channel with that name: bring it back instead",
                )
                .into()),
                Some(open) => Ok(open),
                None => {
                    let conversation_id = open_channel(tx, &wanted.place, &name, now)?;
                    let body = ChangeBody::ChannelChanged { conversation_id };
                    changes::record(tx, now, &wanted.place, &body)?;
                    find(tx, caller, conversation_id)
                }
            }
        })
    }

    /// The id of a place's channel.
    pub fn channel(&self, caller: &Caller, place: &PlaceKey, name: &str) -> Result<i64> {
        may_take_part(caller, place, Topic::Channel)?;
        let name = channel_name(name)?;
        self.read(|db| {
            db.prepare_cached("SELECT id FROM conversations WHERE place = ?1 AND channel = ?2")?
                .query_row(params![place.as_str(), name], |r| r.get(0))
                .optional()?
                .ok_or_else(|| Refusal::not_found("there is no such channel in this place").into())
        })
    }

    /// Archives a channel or brings it back, and with it what no dockmaster has read there.
    pub fn archive_channel(
        &self,
        caller: &Caller,
        id: i64,
        archived: bool,
        now: i64,
    ) -> Result<Conversation> {
        may_change_channels(caller)?;
        self.write(|tx| {
            let found = find(tx, caller, id)?;
            let ConversationKind::Channel { name, archived_at } = &found.about else {
                return Err(Refusal::not_found("there is no such channel").into());
            };
            if archived == archived_at.is_some() {
                return Ok(found);
            }
            if archived {
                check_may_archive(name)?;
            }
            tx.execute(
                "UPDATE conversations SET archived_at = ?2 WHERE id = ?1",
                params![id, archived.then_some(now)],
            )?;
            if !archived && let Some(dockmaster) = fleet::dockmaster_of(tx, found.place.as_str())? {
                catch_up(tx, &found.place, &dockmaster, now)?;
            }
            let body = ChangeBody::ChannelChanged {
                conversation_id: id,
            };
            changes::record(tx, now, &found.place, &body)?;
            find(tx, caller, id)
        })
    }

    /// The newest page of posts, or the page before the post `before`.
    pub fn posts(
        &self,
        caller: &Caller,
        id: i64,
        before: Option<i64>,
        limit: Option<usize>,
    ) -> Result<PostsResponse> {
        let limit = page(limit)?;
        self.read(|db| {
            let conversation = find(db, caller, id)?;
            let mut posts = posts(db, id, before.unwrap_or(i64::MAX), limit + 1)?;
            let older = posts.len() > limit;
            if older {
                posts.remove(0);
            }
            Ok(PostsResponse {
                conversation,
                posts,
                older,
            })
        })
    }

    /// Writes a post, or answers with the one this caller wrote here with the same key.
    pub fn write_post(
        &self,
        caller: &Caller,
        id: i64,
        wanted: &WritePost,
        now: i64,
    ) -> Result<Post> {
        self.write_as(caller, id, wanted, Origin::Written, now)
    }

    /// Asks something: a dockmaster the person, and a skipper its dockmaster. It waits until they say something in that
    /// conversation.
    pub fn ask(&self, caller: &Caller, id: i64, wanted: &WritePost, now: i64) -> Result<Post> {
        let about = self.read(|db| by_id(db, id))?;
        may_ask(caller, topic(&about))?;
        self.write_as(caller, id, wanted, Origin::Asked, now)
    }

    /// The questions that nobody answered in every place, oldest first. A dockmaster's are for the person.
    pub fn open_asks(&self) -> Result<Vec<OpenAsk>> {
        self.read(|db| {
            let found: Vec<(i64, i64)> = db
                .prepare_cached(&format!(
                    "SELECT s.conversation_id, s.id {OPEN_ASKS} ORDER BY s.id"
                ))?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            found
                .into_iter()
                .map(|(conversation, ask)| {
                    Ok(OpenAsk {
                        conversation: by_id(db, conversation)?,
                        post: post(db, conversation, ask)?,
                    })
                })
                .collect()
        })
    }

    fn write_as(
        &self,
        caller: &Caller,
        id: i64,
        wanted: &WritePost,
        origin: Origin,
        now: i64,
    ) -> Result<Post> {
        let text = rules::post(&wanted.text)?;
        let key = wanted.key.as_deref().map(rules::key).transpose()?;
        let author = caller.as_actor();
        self.write(|tx| {
            let conversation = find(tx, caller, id)?;
            if let Some(key) = &key
                && let Some(used) = find_key(tx, key)?
            {
                let same = used.conversation == id && used.author == author;
                if !same || used.change.is_some() {
                    return Err(key_taken().into());
                }
                return post(tx, id, used.post);
            }
            if let ConversationKind::Channel { archived_at, .. } = &conversation.about {
                check_takes_posts(archived_at.is_some())?;
            }
            let about = topic(&conversation);
            let addressed = match about {
                Topic::Direct(agent) => Some(agent),
                Topic::Channel | Topic::Ticket => None,
            };
            for agent in wanted.mentions.iter().chain(addressed) {
                may_take_part(&fleet::caller(tx, agent)?, &conversation.place, about)?;
            }
            let holder = holder(tx, id)?;
            let new = NewPost {
                text: &text,
                change: None,
                key: key.as_deref(),
                origin,
                audience: Audience {
                    holder: holder.as_ref(),
                    addressed,
                    mentioned: &wanted.mentions,
                    typed_to: None,
                },
            };
            let post_id = say(tx, id, &author, &new, now)?;
            post(tx, id, post_id)
        })
    }

    /// Notes how far the person has read. It never goes backwards, nor past the newest post.
    pub fn mark_read(&self, caller: &Caller, id: i64, through: i64, now: i64) -> Result<()> {
        may_mark_read(caller)?;
        self.write(|tx| {
            let conversation = find(tx, caller, id)?;
            let moved = tx.execute(
                "UPDATE conversations SET read_through = n.id
                 FROM (SELECT MAX(id) AS id FROM posts WHERE conversation_id = ?1 AND id <= ?2) n
                 WHERE conversations.id = ?1 AND n.id > read_through",
                params![id, through],
            )?;
            if moved > 0 {
                let body = ChangeBody::Read {
                    conversation_id: id,
                };
                changes::record(tx, now, &conversation.place, &body)?;
            }
            Ok(())
        })
    }
}
