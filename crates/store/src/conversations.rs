//! Conversations and their posts. A ticket's changes are posts too, so one id sequence orders everything.

use crate::people::{self, Named, People};
use crate::{Result, Store, changes, fleet, news, places, sessions, unreadable};
use boathouse_domain::conversations::{
    self as rules, Topic, channel_name, check_may_archive, check_takes_posts, may_ask,
    may_change_channels, may_mark_read, may_take_part, page,
};
use boathouse_domain::deliveries::{News, Origin, Said, Way, answers, judge_of, recipients, way};
use boathouse_domain::plans::Judge;
use boathouse_domain::tickets::{TicketNumber, TicketState, UpdateKind};
use boathouse_domain::{Actor, AgentId, Caller, PlaceKey, Refusal};
use boathouse_protocol::{
    Ask, ChangeBody, Conversation, ConversationKind, OpenAsk, OpenChannel, Person, Post,
    PostsResponse, Progress, Receipt, WritePost,
};
use rusqlite::{Connection, OptionalExtension, Params, Row, Transaction, params};
use std::collections::HashMap;

pub(crate) struct NewPost<'a> {
    pub text: &'a str,
    pub change: Option<UpdateKind>,
    pub key: Option<&'a str>,
    pub origin: Origin,
    pub audience: Audience<'a>,
}

/// Agents that a post may be for. `boathouse-domain` decides which of them it is.
#[derive(Clone, Copy, Default)]
pub(crate) struct Audience<'a> {
    pub holder: Option<&'a AgentId>,
    pub addressed: Option<&'a AgentId>,
    pub mentioned: &'a [AgentId],
    /// The person typed it at this agent's terminal. It answers only what that agent asked.
    pub typed_to: Option<&'a AgentId>,
}

/// Asks that nobody answered, of agents that were not closed since.
const OPEN_ASKS: &str = "
FROM posts s JOIN agents a ON a.id = s.author_agent
JOIN docks d ON d.id = a.dock_id LEFT JOIN boats b ON b.id = a.boat_id
WHERE s.asks = 1 AND s.answered_by IS NULL AND COALESCE(b.closed_at, d.ended_at) IS NULL";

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
    (SELECT MAX(s.id) FROM posts s WHERE s.conversation_id = c.id) AS newest,
    CASE WHEN c.agent_id IS NOT NULL THEN 'agent' END, c.agent_id,
    (SELECT COUNT(*) FROM posts s WHERE s.conversation_id = c.id AND s.author_kind = 'human' AND s.change IS NULL
        AND NOT EXISTS (SELECT 1 FROM deliveries d WHERE d.post_id = s.id AND d.answer IS NOT NULL)
        AND (EXISTS (SELECT 1 FROM deliveries d WHERE d.post_id = s.id)
            OR (c.channel IS NOT NULL AND NOT EXISTS (SELECT 1 FROM posts q WHERE q.answered_by = s.id))))
FROM conversations c LEFT JOIN tickets t ON t.id = c.ticket_id";

fn conversation(db: &Connection, r: &Row<'_>) -> Result<Conversation> {
    let place = PlaceKey::parse(&r.get::<_, String>(1)?).map_err(|_| unreadable("a place"))?;
    let about = match (
        r.get::<_, Option<String>>(2)?,
        r.get::<_, Option<u32>>(5)?,
        r.get::<_, Option<String>>(7)?,
        Named::from_row(r, 11)?,
    ) {
        (Some(name), None, None, None) => ConversationKind::Channel {
            name,
            archived_at: r.get(3)?,
        },
        (None, None, None, Some(agent)) => ConversationKind::Direct {
            agent: People::load(db, [Some(&agent)])?.get(&agent)?,
        },
        (None, Some(number), Some(state), None) => ConversationKind::Ticket {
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
        unanswered: r.get(13)?,
        last_post_at: r.get(9)?,
    })
}

fn select(db: &Connection, which: &str, params: impl Params) -> Result<Vec<Conversation>> {
    let mut query = db.prepare_cached(&format!("{CONVERSATION} {which}"))?;
    let mut rows = query.query(params)?;
    let mut found = Vec::new();
    while let Some(row) = rows.next()? {
        found.push(conversation(db, row)?);
    }
    Ok(found)
}

pub(crate) fn by_id(db: &Connection, id: i64) -> Result<Conversation> {
    select(db, "WHERE c.id = ?1", [id])?
        .pop()
        .ok_or_else(|| Refusal::not_found("there is no such conversation").into())
}

/// The conversation, if the caller takes part in it.
fn find(db: &Connection, caller: &Caller, id: i64) -> Result<Conversation> {
    let found = by_id(db, id)?;
    may_take_part(caller, &found.place, topic(&found))?;
    Ok(found)
}

fn topic(conversation: &Conversation) -> Topic<'_> {
    match &conversation.about {
        ConversationKind::Channel { .. } => Topic::Channel,
        ConversationKind::Ticket { .. } => Topic::Ticket,
        ConversationKind::Direct { agent } => match agent {
            Person::Dockmaster { agent_id, .. } | Person::Skipper { agent_id, .. } => {
                Topic::Direct(agent_id)
            }
            // Only an agent has a direct line, so this one is nobody's.
            Person::Human | Person::Program => Topic::Channel,
        },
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
        .try_for_each(|post| sessions::announce(tx, *post, now))
}

pub(crate) fn direct_line(db: &Connection, agent: &AgentId) -> Result<i64> {
    Ok(db
        .prepare_cached("SELECT id FROM conversations WHERE agent_id = ?1")?
        .query_row([agent.as_str()], |r| r.get(0))?)
}

/// Writes a post, puts it before the agents it is for, and announces it. It may answer questions that are open there.
pub(crate) fn say(
    tx: &Transaction<'_>,
    conversation: i64,
    author: &Actor,
    post: &NewPost<'_>,
    now: i64,
) -> Result<i64> {
    let post_id = insert_post(tx, conversation, author, post, now)?;
    let judge = match author {
        Actor::Human => Some(Judge::Person),
        Actor::Agent(agent) if fleet::is_dockmaster(tx, agent)? => Some(Judge::Dockmaster),
        Actor::Agent(_) | Actor::Program => None,
    };
    let asked_by = match judge {
        Some(by) => {
            let of = post.audience.typed_to;
            answer_asks(tx, conversation, post_id, of, |asked| {
                answers(by, asked, post.origin, post.text)
            })?
        }
        None => Vec::new(),
    };
    let (place, ticket, in_channel): (String, Option<u32>, bool) = tx
        .prepare_cached(
            "SELECT c.place, t.number, c.channel IS NOT NULL FROM conversations c LEFT JOIN tickets t ON t.id = c.ticket_id
             WHERE c.id = ?1",
        )?
        .query_row([conversation], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?;
    let over = if in_channel || ticket.is_some() {
        fleet::dockmaster_of(tx, &place)?
    } else {
        None
    };
    let said = Said {
        author,
        origin: post.origin,
        change: post.change,
        over: over.as_ref(),
        in_channel,
        holder: post.audience.holder,
        addressed: post.audience.addressed,
        mentioned: post.audience.mentioned,
        asked_by: &asked_by,
        typed_to: post.audience.typed_to,
    };
    for agent in recipients(said) {
        let way = way(said, &agent, fleet::is_dockmaster(tx, &agent)?);
        news::deliver(tx, post_id, &agent, way)?;
    }
    if let Actor::Agent(agent) = author
        && post.origin != Origin::Captured
        && !post.text.is_empty()
    {
        answer_updates(tx, conversation, agent, post_id, now)?;
    }
    let place = PlaceKey::parse(&place).map_err(|_| unreadable("a place"))?;
    let body = ChangeBody::Posted {
        conversation_id: conversation,
        post_id,
        ticket: ticket.map(TicketNumber),
    };
    changes::record(tx, now, &place, &body)?;
    Ok(post_id)
}

/// What an agent writes in a conversation answers the updates that it has read there. No turn does: the line that counts
/// them starts one for all of them together.
fn answer_updates(
    tx: &Transaction<'_>,
    conversation: i64,
    agent: &AgentId,
    answer: i64,
    now: i64,
) -> Result<()> {
    let answered: Vec<i64> = tx
        .prepare_cached(
            "UPDATE deliveries SET answer = ?3
             WHERE agent_id = ?2 AND news IS NOT NULL AND taken_at IS NOT NULL AND answer IS NULL
               AND post_id IN (SELECT id FROM posts WHERE conversation_id = ?1)
             RETURNING post_id",
        )?
        .query_map(params![conversation, agent.as_str(), answer], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    answered
        .into_iter()
        .try_for_each(|post| sessions::announce(tx, post, now))
}

/// Notes the answer to each open question, of one agent or of all, that `answers` says it is one for, and says who asked.
fn answer_asks(
    tx: &Transaction<'_>,
    conversation: i64,
    answer: i64,
    of: Option<&AgentId>,
    answers: impl Fn(Judge) -> bool,
) -> Result<Vec<AgentId>> {
    let open: Vec<(i64, String, bool)> = tx
        .prepare_cached(&format!(
            "SELECT s.id, s.author_agent, a.kind = 'dockmaster' {OPEN_ASKS} AND s.conversation_id = ?1
             AND (?2 IS NULL OR s.author_agent = ?2) ORDER BY s.id"
        ))?
        .query_map(params![conversation, of.map(AgentId::as_str)], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    open.into_iter()
        .filter(|(_, _, is_dockmaster)| answers(judge_of(*is_dockmaster)))
        .map(|(ask, agent, _)| {
            tx.prepare_cached("UPDATE posts SET answered_by = ?2 WHERE id = ?1")?
                .execute([ask, answer])?;
            AgentId::parse(&agent).map_err(|_| unreadable("an agent"))
        })
        .collect()
}

fn insert_post(
    tx: &Transaction<'_>,
    conversation: i64,
    author: &Actor,
    post: &NewPost<'_>,
    now: i64,
) -> Result<i64> {
    let (kind, agent) = people::columns(author);
    tx.prepare_cached(
        "INSERT INTO posts (conversation_id, author_kind, author_agent, at, text, change, key, asks)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )?
    .execute(params![
        conversation,
        kind,
        agent,
        now,
        post.text,
        post.change.map(UpdateKind::as_str),
        post.key,
        post.origin == Origin::Asked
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

pub(crate) fn update_kind(raw: &str) -> Result<UpdateKind> {
    UpdateKind::parse(raw).ok_or_else(|| unreadable("a ticket change"))
}

/// Up to `limit` posts before `before`, oldest first.
fn posts(db: &Connection, conversation: i64, before: i64, limit: usize) -> Result<Vec<Post>> {
    let mut query = db.prepare_cached(
        "SELECT s.id, s.at, s.text, s.change, s.author_kind, s.author_agent, s.asks, s.answered_by,
            COALESCE(b.closed_at, d.ended_at) IS NOT NULL
         FROM posts s LEFT JOIN agents a ON a.id = s.author_agent
         LEFT JOIN docks d ON d.id = a.dock_id LEFT JOIN boats b ON b.id = a.boat_id
         WHERE s.conversation_id = ?1 AND s.id < ?2 ORDER BY s.id DESC LIMIT ?3",
    )?;
    let rows = query.query_map(params![conversation, before, limit as i64], |r| {
        Ok((
            r.get(0)?,
            r.get(1)?,
            r.get(2)?,
            r.get::<_, Option<String>>(3)?,
            Named::from_row(r, 4)?,
            match (r.get(6)?, r.get(7)?, r.get(8)?) {
                (false, ..) => None,
                (true, Some(by), _) => Some(Ask::Answered { by }),
                (true, None, false) => Some(Ask::Open),
                (true, None, true) => Some(Ask::Withdrawn),
            },
        ))
    })?;
    let mut rows = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    rows.reverse();
    let people = People::load(db, rows.iter().map(|row| row.4.as_ref()))?;
    let ids: Vec<i64> = rows.iter().map(|row| row.0).collect();
    let mut receipts = receipts(db, &ids)?;
    rows.into_iter()
        .map(|(id, at, text, change, author, ask)| {
            Ok(Post {
                id,
                author: people
                    .maybe(author.as_ref())?
                    .ok_or_else(|| unreadable("a post"))?,
                at,
                text,
                change: change.as_deref().map(update_kind).transpose()?,
                receipts: receipts.remove(&id).unwrap_or_default(),
                ask,
            })
        })
        .collect()
}

fn receipts(db: &Connection, posts: &[i64]) -> Result<HashMap<i64, Vec<Receipt>>> {
    let posts = serde_json::to_string(posts).map_err(|_| unreadable("a post"))?;
    let mut query = db.prepare_cached(
        "SELECT post_id, taken_at, answer, 'agent', agent_id FROM deliveries
         WHERE post_id IN (SELECT value FROM json_each(?1)) ORDER BY post_id, agent_id",
    )?;
    let rows = query
        .query_map([posts], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, Named::from_row(r, 3)?))
        })?
        .collect::<rusqlite::Result<Vec<(i64, Option<i64>, Option<i64>, Option<Named>)>>>()?;
    let people = People::load(db, rows.iter().map(|row| row.3.as_ref()))?;
    let mut found: HashMap<i64, Vec<Receipt>> = HashMap::new();
    for (post, taken, answer, agent) in rows {
        let progress = match (taken, answer) {
            (None, _) => Progress::Posted,
            (Some(at), None) => Progress::Taken { at },
            (Some(at), Some(by)) => Progress::Answered { at, by },
        };
        let agent = people
            .maybe(agent.as_ref())?
            .ok_or_else(|| unreadable("a receipt"))?;
        found
            .entry(post)
            .or_default()
            .push(Receipt { agent, progress });
    }
    Ok(found)
}

/// The conversations in which an agent waits for the person, the one with its oldest ask first.
pub(crate) fn asked_in(db: &Connection, agent: &AgentId) -> Result<Vec<i64>> {
    Ok(db
        .prepare_cached(&format!(
            "SELECT s.conversation_id {OPEN_ASKS} AND s.author_agent = ?1
             GROUP BY s.conversation_id ORDER BY MIN(s.id)"
        ))?
        .query_map([agent.as_str()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// The agent that holds the ticket this conversation belongs to. A finished ticket nobody holds, but who finished it
/// still hears of what is said there, as long as its boat is open.
pub(crate) fn holder(db: &Connection, conversation: i64) -> Result<Option<AgentId>> {
    let agent: Option<String> = db
        .prepare_cached(
            "SELECT CASE WHEN t.state = 'done' THEN (
                 SELECT CASE WHEN b.closed_at IS NULL THEN a.id END
                 FROM posts s LEFT JOIN agents a ON a.id = s.author_agent LEFT JOIN boats b ON b.id = a.boat_id
                 WHERE s.conversation_id = c.id AND s.change = 'done' ORDER BY s.id DESC LIMIT 1)
             ELSE t.holder_agent END
             FROM conversations c LEFT JOIN tickets t ON t.id = c.ticket_id WHERE c.id = ?1",
        )?
        .query_row([conversation], |r| r.get(0))?;
    agent
        .map(|raw| AgentId::parse(&raw).map_err(|_| unreadable("an agent")))
        .transpose()
}

fn post(db: &Connection, conversation: i64, id: i64) -> Result<Post> {
    posts(db, conversation, id + 1, 1)?
        .pop()
        .filter(|post| post.id == id)
        .ok_or_else(|| unreadable("a post"))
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
