//! Conversations and their posts. A ticket's changes are posts too, so one id sequence orders everything.

use crate::people::{self, Named, People};
use crate::{Result, Store, changes, places, unreadable};
use boathouse_domain::conversations::{
    self as rules, Topic, channel_name, check_may_archive, check_takes_posts, may_mark_read,
    may_take_part, page,
};
use boathouse_domain::tickets::{TicketNumber, TicketState, UpdateKind};
use boathouse_domain::{Actor, AgentId, Caller, PlaceKey, Refusal};
use boathouse_protocol::{
    ChangeBody, Conversation, ConversationKind, OpenChannel, Post, PostsResponse, WritePost,
};
use rusqlite::{Connection, OptionalExtension, Params, Row, Transaction, params};

pub(crate) struct NewPost<'a> {
    pub text: &'a str,
    pub change: Option<UpdateKind>,
    pub key: Option<&'a str>,
}

/// What a key was used for the first time.
pub(crate) struct UsedKey {
    pub post: i64,
    pub conversation: i64,
    pub place: PlaceKey,
    pub ticket: Option<TicketNumber>,
    pub author: Actor,
    pub change: Option<UpdateKind>,
}

const CONVERSATION: &str = "
SELECT c.id, c.place, c.channel, c.archived_at, c.read_through, t.number, t.title, t.state,
    (SELECT COUNT(*) FROM posts s WHERE s.conversation_id = c.id AND s.id > c.read_through AND s.author_kind <> 'human')
        AS unread,
    (SELECT s.at FROM posts s WHERE s.conversation_id = c.id ORDER BY s.id DESC LIMIT 1),
    (SELECT MAX(s.id) FROM posts s WHERE s.conversation_id = c.id) AS newest
FROM conversations c LEFT JOIN tickets t ON t.id = c.ticket_id";

fn conversation(r: &Row<'_>) -> Result<Conversation> {
    let place = PlaceKey::parse(&r.get::<_, String>(1)?).map_err(|_| unreadable("a place"))?;
    let about = match (
        r.get::<_, Option<String>>(2)?,
        r.get::<_, Option<u32>>(5)?,
        r.get::<_, Option<String>>(7)?,
    ) {
        (Some(name), None, None) => ConversationKind::Channel {
            name,
            archived_at: r.get(3)?,
        },
        (None, Some(number), Some(state)) => ConversationKind::Ticket {
            number: TicketNumber(number),
            title: r.get(6)?,
            state: TicketState::parse(&state).ok_or_else(|| unreadable("a ticket state"))?,
        },
        _ => return Err(unreadable("a conversation")),
    };
    Ok(Conversation {
        id: r.get(0)?,
        place,
        about,
        read_through: r.get(4)?,
        unread: r.get(8)?,
        last_post_at: r.get(9)?,
    })
}

fn select(db: &Connection, which: &str, params: impl Params) -> Result<Vec<Conversation>> {
    let mut query = db.prepare_cached(&format!("{CONVERSATION} {which}"))?;
    let mut rows = query.query(params)?;
    let mut found = Vec::new();
    while let Some(row) = rows.next()? {
        found.push(conversation(row)?);
    }
    Ok(found)
}

/// The conversation, if the caller takes part in it.
fn find(db: &Connection, caller: &Caller, id: i64) -> Result<Conversation> {
    let found = select(db, "WHERE c.id = ?1", [id])?
        .pop()
        .ok_or_else(|| Refusal::not_found("there is no such conversation"))?;
    may_take_part(caller, &found.place, topic(&found))?;
    Ok(found)
}

fn topic(conversation: &Conversation) -> Topic {
    match conversation.about {
        ConversationKind::Channel { .. } => Topic::Channel,
        ConversationKind::Ticket { .. } => Topic::Ticket,
    }
}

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

/// Writes a post. The caller announces it.
pub(crate) fn insert_post(
    tx: &Transaction<'_>,
    conversation: i64,
    author: &Actor,
    post: &NewPost<'_>,
    now: i64,
) -> Result<i64> {
    let (kind, agent) = people::columns(author);
    tx.prepare_cached(
        "INSERT INTO posts (conversation_id, author_kind, author_agent, at, text, change, key)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?
    .execute(params![
        conversation,
        kind,
        agent,
        now,
        post.text,
        post.change.map(UpdateKind::as_str),
        post.key
    ])?;
    Ok(tx.last_insert_rowid())
}

pub(crate) fn find_key(db: &Connection, key: &str) -> Result<Option<UsedKey>> {
    let found = db
        .prepare_cached(
            "SELECT s.id, c.id, c.place, t.number, s.change, s.author_kind, s.author_agent
             FROM posts s JOIN conversations c ON c.id = s.conversation_id LEFT JOIN tickets t ON t.id = c.ticket_id
             WHERE s.key = ?1",
        )?
        .query_row([key], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<u32>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, Option<String>>(6)?,
            ))
        })
        .optional()?;
    found
        .map(|(post, conversation, place, ticket, change, kind, agent)| {
            Ok(UsedKey {
                post,
                conversation,
                place: PlaceKey::parse(&place).map_err(|_| unreadable("a place"))?,
                ticket: ticket.map(TicketNumber),
                author: match (kind.as_str(), agent) {
                    ("human", None) => Actor::Human,
                    ("program", None) => Actor::Program,
                    ("agent", Some(id)) => {
                        Actor::Agent(AgentId::parse(&id).map_err(|_| unreadable("an agent"))?)
                    }
                    _ => return Err(unreadable("a person")),
                },
                change: change.as_deref().map(update_kind).transpose()?,
            })
        })
        .transpose()
}

pub(crate) fn key_taken() -> Refusal {
    Refusal::conflict("that key was used for something else: make up a new one")
}

fn update_kind(raw: &str) -> Result<UpdateKind> {
    UpdateKind::parse(raw).ok_or_else(|| unreadable("a ticket change"))
}

/// Up to `limit` posts before `before`, oldest first.
fn posts(db: &Connection, conversation: i64, before: i64, limit: usize) -> Result<Vec<Post>> {
    let mut query = db.prepare_cached(
        "SELECT id, at, text, change, author_kind, author_agent FROM posts
         WHERE conversation_id = ?1 AND id < ?2 ORDER BY id DESC LIMIT ?3",
    )?;
    let rows = query.query_map(params![conversation, before, limit as i64], |r| {
        Ok((
            r.get(0)?,
            r.get(1)?,
            r.get(2)?,
            r.get::<_, Option<String>>(3)?,
            Named::from_row(r, 4)?,
        ))
    })?;
    let mut rows = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    rows.reverse();
    let people = People::load(db, rows.iter().map(|row| row.4.as_ref()))?;
    rows.into_iter()
        .map(|(id, at, text, change, author)| {
            Ok(Post {
                id,
                author: people
                    .maybe(author.as_ref())?
                    .ok_or_else(|| unreadable("a post"))?,
                at,
                text,
                change: change.as_deref().map(update_kind).transpose()?,
            })
        })
        .collect()
}

fn post(db: &Connection, conversation: i64, id: i64) -> Result<Post> {
    posts(db, conversation, id + 1, 1)?
        .pop()
        .filter(|post| post.id == id)
        .ok_or_else(|| unreadable("a post"))
}

impl Store {
    /// Channels by name, then tickets with the newest post first. A closed ticket is listed only while it has something
    /// unread, and an archived channel only when `archived` asks for it.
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
                 ORDER BY c.channel IS NULL, c.channel, newest DESC, c.place",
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
        may_take_part(caller, &wanted.place, Topic::Channel)?;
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

    /// Archives a channel or brings it back.
    pub fn archive_channel(
        &self,
        caller: &Caller,
        id: i64,
        archived: bool,
        now: i64,
    ) -> Result<Conversation> {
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
            let ticket = match &conversation.about {
                ConversationKind::Channel { archived_at, .. } => {
                    check_takes_posts(archived_at.is_some())?;
                    None
                }
                ConversationKind::Ticket { number, .. } => Some(*number),
            };
            let new = NewPost {
                text: &text,
                change: None,
                key: key.as_deref(),
            };
            let post_id = insert_post(tx, id, &author, &new, now)?;
            let body = ChangeBody::Posted {
                conversation_id: id,
                post_id,
                ticket,
            };
            changes::record(tx, now, &conversation.place, &body)?;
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
