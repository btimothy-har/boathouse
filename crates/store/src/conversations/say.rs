//! How a post is written: whom it reaches, and what it answers.

use super::read::{OPEN_ASKS, update_kind};
use crate::{Result, changes, deliveries, fleet, news, people, stored, unreadable};
use hopper_domain::deliveries::{Origin, Said, answers, judge_of, recipients, way};
use hopper_domain::plans::Judge;
use hopper_domain::tickets::{TicketNumber, UpdateKind};
use hopper_domain::{Actor, AgentId, Refusal, WorksiteKey};
use hopper_protocol::ChangeBody;
use rusqlite::{Connection, OptionalExtension, Transaction, params};

pub(crate) struct NewPost<'a> {
    pub text: &'a str,
    pub change: Option<UpdateKind>,
    pub key: Option<&'a str>,
    pub origin: Origin,
    pub audience: Audience<'a>,
}

/// Agents that a post may be for. `hopper-domain` decides which of them it is.
#[derive(Clone, Copy, Default)]
pub(crate) struct Audience<'a> {
    pub holder: Option<&'a AgentId>,
    pub addressed: Option<&'a AgentId>,
    pub mentioned: &'a [AgentId],
    /// The person typed it at this agent's terminal. It answers only what that agent asked.
    pub typed_to: Option<&'a AgentId>,
}

/// What a key was used for the first time.
pub(crate) struct UsedKey {
    pub post: i64,
    pub conversation: i64,
    pub worksite: WorksiteKey,
    pub ticket: Option<TicketNumber>,
    pub author: Actor,
    pub change: Option<UpdateKind>,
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
        Actor::Agent(agent) if fleet::is_foreman(tx, agent)? => Some(Judge::Foreman),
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
    let (worksite, ticket, in_channel): (String, Option<u32>, bool) = tx
        .prepare_cached(
            "SELECT c.worksite, t.number, c.channel IS NOT NULL FROM conversations c LEFT JOIN tickets t ON t.id = c.ticket_id
             WHERE c.id = ?1",
        )?
        .query_row([conversation], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?;
    let over = if in_channel || ticket.is_some() {
        fleet::foreman_of(tx, &worksite)?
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
        let way = way(said, &agent, fleet::is_foreman(tx, &agent)?);
        news::deliver(tx, post_id, &agent, way)?;
    }
    if let Actor::Agent(agent) = author
        && post.origin != Origin::Captured
        && !post.text.is_empty()
    {
        answer_updates(tx, conversation, agent, post_id, now)?;
    }
    let worksite = stored::worksite_key(&worksite)?;
    let body = ChangeBody::Posted {
        conversation_id: conversation,
        post_id,
        ticket: ticket.map(TicketNumber),
    };
    changes::record(tx, now, &worksite, &body)?;
    Ok(post_id)
}

/// What an agent writes in a conversation answers the updates that it has read there. No turn does: the line that
/// counts them starts one for all of them together.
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
        .try_for_each(|post| deliveries::announce(tx, post, now))
}

/// Notes the answer to each open question, of one agent or of all, that `answers` says it is one for, and says who
/// asked.
fn answer_asks(
    tx: &Transaction<'_>,
    conversation: i64,
    answer: i64,
    of: Option<&AgentId>,
    answers: impl Fn(Judge) -> bool,
) -> Result<Vec<AgentId>> {
    let open: Vec<(i64, String, bool)> = tx
        .prepare_cached(&format!(
            "SELECT s.id, s.author_agent, a.kind = 'foreman' {OPEN_ASKS} AND s.conversation_id = ?1
             AND (?2 IS NULL OR s.author_agent = ?2) ORDER BY s.id"
        ))?
        .query_map(params![conversation, of.map(AgentId::as_str)], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    open.into_iter()
        .filter(|(_, _, is_foreman)| answers(judge_of(*is_foreman)))
        .map(|(ask, agent, _)| {
            tx.prepare_cached("UPDATE posts SET answered_by = ?2 WHERE id = ?1")?
                .execute([ask, answer])?;
            stored::agent_id(&agent)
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
            "SELECT s.id, c.id, c.worksite, t.number, s.change, s.author_kind, s.author_agent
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
        .map(
            |(post, conversation, worksite, ticket, change, kind, agent)| {
                Ok(UsedKey {
                    post,
                    conversation,
                    worksite: stored::worksite_key(&worksite)?,
                    ticket: ticket.map(TicketNumber),
                    author: match (kind.as_str(), agent) {
                        ("human", None) => Actor::Human,
                        ("program", None) => Actor::Program,
                        ("agent", Some(id)) => Actor::Agent(stored::agent_id(&id)?),
                        _ => return Err(unreadable("a person")),
                    },
                    change: change.as_deref().map(update_kind).transpose()?,
                })
            },
        )
        .transpose()
}

pub(crate) fn key_taken() -> Refusal {
    Refusal::conflict("that key was used for something else: make up a new one")
}
