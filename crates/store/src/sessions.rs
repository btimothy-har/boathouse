//! An agent's runs, and the posts they are handed. A session's adapter sends each report until it is answered, so every
//! write here can come twice and happens once.

use crate::conversations::{self, NewPost};
use crate::people::{Named, People};
use crate::tokens::{self, NewToken};
use crate::{Result, Store, agents, changes, fleet, unreadable};
use boathouse_domain::deliveries::{
    Answer, Ending, Origin, SinceAsked, answer, dockmaster_hears_answer,
};
use boathouse_domain::tickets::{TicketNumber, UpdateKind};
use boathouse_domain::{Actor, AgentId, PlaceKey, Refusal, SessionId};
use boathouse_protocol::{ChangeBody, ConversationKind, Person};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use std::borrow::Cow;

/// A post on its way to an agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handed {
    /// Names this delivery. The same post keeps it until it is taken.
    pub mark: String,
    pub author: Person,
    pub about: ConversationKind,
    pub place: PlaceKey,
    /// What the post did to its ticket, if anything. Then its text may be empty.
    pub change: Option<UpdateKind>,
    pub text: String,
}

/// The end of a turn, as the session reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended<'a> {
    /// The mark of the post that started it.
    pub started_by: Option<&'a str>,
    pub how: Ending,
    pub last_words: Option<&'a str>,
}

/// Ends the run an agent has, if any, and its credential.
pub(crate) fn end_of(tx: &Transaction<'_>, agent: &AgentId, now: i64) -> Result<()> {
    tx.execute(
        "UPDATE tokens SET ended_at = ?2 WHERE ended_at IS NULL
         AND session_id IN (SELECT id FROM sessions WHERE agent_id = ?1 AND ended_at IS NULL)",
        params![agent.as_str(), now],
    )?;
    tx.execute(
        "UPDATE sessions SET ended_at = ?2 WHERE agent_id = ?1 AND ended_at IS NULL",
        params![agent.as_str(), now],
    )?;
    Ok(())
}

impl Store {
    /// Records a new run of an agent with its credential. Refused while another run of it goes on.
    pub fn start_session(
        &self,
        session: &SessionId,
        agent: &AgentId,
        token: &NewToken<'_>,
        now: i64,
    ) -> Result<()> {
        self.write(|tx| {
            fleet::caller(tx, agent)?;
            let running: bool = tx
                .prepare_cached(
                    "SELECT EXISTS (SELECT 1 FROM sessions WHERE agent_id = ?1 AND ended_at IS NULL)",
                )?
                .query_row([agent.as_str()], |r| r.get(0))?;
            if running {
                return Err(Refusal::conflict("that agent is running already: stop it first").into());
            }
            tx.execute(
                "INSERT INTO sessions (id, agent_id, started_at) VALUES (?1, ?2, ?3)",
                params![session.as_str(), agent.as_str(), now],
            )?;
            tokens::insert(tx, token, "session", Some(session), now, None)
        })
    }

    /// Ends a run and its credential. Ending it again changes nothing.
    pub fn end_session(&self, session: &SessionId, now: i64) -> Result<()> {
        self.write(|tx| {
            let agent: Option<String> = tx
                .prepare_cached("SELECT agent_id FROM sessions WHERE id = ?1 AND ended_at IS NULL")?
                .query_row([session.as_str()], |r| r.get(0))
                .optional()?;
            let Some(agent) = agent else { return Ok(()) };
            end_of(
                tx,
                &AgentId::parse(&agent).map_err(|_| unreadable("an agent"))?,
                now,
            )
        })
    }

    /// The newest run of an agent, ended or not.
    pub fn last_session(&self, agent: &AgentId) -> Result<Option<SessionId>> {
        self.read(|db| {
            let found: Option<String> = db
                .prepare_cached(
                    "SELECT id FROM sessions WHERE agent_id = ?1 ORDER BY started_at DESC, rowid DESC LIMIT 1",
                )?
                .query_row([agent.as_str()], |r| r.get(0))
                .optional()?;
            found
                .map(|id| SessionId::parse(&id).map_err(|_| unreadable("a session")))
                .transpose()
        })
    }

    pub fn is_session_open(&self, session: &SessionId) -> Result<bool> {
        self.read(|db| {
            Ok(db
                .prepare_cached(
                    "SELECT EXISTS (SELECT 1 FROM sessions WHERE id = ?1 AND ended_at IS NULL)",
                )?
                .query_row([session.as_str()], |r| r.get(0))?)
        })
    }

    /// Notes which of the engine's conversations a session is in.
    pub fn open_session(&self, session: &SessionId, reference: &str, now: i64) -> Result<()> {
        self.write(|tx| {
            let first = tx.execute(
                "UPDATE sessions SET opened_at = ?2 WHERE id = ?1 AND opened_at IS NULL",
                params![session.as_str(), now],
            )?;
            tx.execute(
                "UPDATE sessions SET reference = ?2 WHERE id = ?1",
                params![session.as_str(), reference],
            )?;
            if first > 0 {
                agents::changed(tx, &agent_of(tx, session)?, now)?;
            }
            Ok(())
        })
    }

    /// The engine's conversation that an agent was in last, to go on with in its next run.
    pub fn last_reference(&self, agent: &AgentId) -> Result<Option<String>> {
        self.read(|db| {
            Ok(db
                .prepare_cached(
                    "SELECT reference FROM sessions WHERE agent_id = ?1 AND reference IS NOT NULL
                     ORDER BY started_at DESC, rowid DESC LIMIT 1",
                )?
                .query_row([agent.as_str()], |r| r.get(0))
                .optional()?)
        })
    }

    /// The oldest post for this session's agent that was neither taken nor is held. `mark` is used when the post has
    /// none yet.
    pub fn next_post(
        &self,
        session: &SessionId,
        holding: &[String],
        mark: &str,
    ) -> Result<Option<Handed>> {
        let holding = serde_json::to_string(holding).map_err(|_| unreadable("a mark"))?;
        self.write(|tx| {
            let agent = agent_of(tx, session)?;
            let found: Option<(i64, Option<String>)> = tx
                .prepare_cached(
                    "SELECT post_id, mark FROM deliveries
                     WHERE agent_id = ?1 AND taken_at IS NULL
                       AND (mark IS NULL OR mark NOT IN (SELECT value FROM json_each(?2)))
                     ORDER BY post_id LIMIT 1",
                )?
                .query_row(params![agent.as_str(), holding], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .optional()?;
            let Some((post, known)) = found else {
                return Ok(None);
            };
            if known.is_none() {
                tx.prepare_cached(
                    "UPDATE deliveries SET mark = ?3 WHERE post_id = ?1 AND agent_id = ?2",
                )?
                .execute(params![post, agent.as_str(), mark])?;
            }
            handed(tx, post, known.unwrap_or_else(|| mark.to_owned())).map(Some)
        })
    }

    /// Takes every post for this session's agent that was not handed out, oldest first. For an agent that reads its posts
    /// with a tool. The same `call` again answers with the same posts.
    pub fn take_new(&self, session: &SessionId, call: &str, now: i64) -> Result<Vec<Handed>> {
        self.write(|tx| {
            let agent = agent_of(tx, session)?;
            let find = |tx: &Transaction<'_>| -> Result<Vec<i64>> {
                Ok(tx
                    .prepare_cached(
                        "SELECT post_id FROM deliveries
                         WHERE agent_id = ?1 AND taken_by = ?2 AND taken_call = ?3 ORDER BY post_id",
                    )?
                    .query_map(params![agent.as_str(), session.as_str(), call], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?)
            };
            let mut found = find(tx)?;
            if found.is_empty() {
                tx.prepare_cached(
                    "UPDATE deliveries SET taken_at = ?4, taken_by = ?2, taken_call = ?3,
                         taken_after = (SELECT MAX(id) FROM posts)
                     WHERE agent_id = ?1 AND taken_at IS NULL AND mark IS NULL",
                )?
                .execute(params![agent.as_str(), session.as_str(), call, now])?;
                found = find(tx)?;
                for post in &found {
                    announce(tx, *post, now)?;
                }
            }
            found
                .into_iter()
                .map(|post| handed(tx, post, String::new()))
                .collect()
        })
    }

    /// The tickets an agent holds in the place it works in and elsewhere, oldest first.
    pub fn held_by(&self, agent: &AgentId) -> Result<Vec<(PlaceKey, TicketNumber)>> {
        self.read(|db| {
            db.prepare_cached(
                "SELECT place, number FROM tickets WHERE holder_agent = ?1 ORDER BY held_since, id",
            )?
            .query_map([agent.as_str()], |r| {
                Ok((r.get::<_, String>(0)?, r.get(1)?))
            })?
            .map(|row| {
                let (place, number) = row?;
                let place = PlaceKey::parse(&place).map_err(|_| unreadable("a place"))?;
                Ok((place, TicketNumber(number)))
            })
            .collect()
        })
    }

    /// Notes that a post entered a turn. A mark nobody knows is passed over: the store may have been put back to before
    /// it was minted, and the session would otherwise report it for ever.
    pub fn take(&self, session: &SessionId, mark: &str, now: i64) -> Result<()> {
        self.write(|tx| {
            let agent = agent_of(tx, session)?;
            let taken: Option<i64> = tx
                .prepare_cached(
                    "UPDATE deliveries SET taken_at = ?4, taken_by = ?3,
                         taken_after = (SELECT MAX(id) FROM posts)
                     WHERE mark = ?1 AND agent_id = ?2 AND taken_at IS NULL RETURNING post_id",
                )?
                .query_row(params![mark, agent.as_str(), session.as_str(), now], |r| {
                    r.get(0)
                })
                .optional()?;
            match taken {
                Some(post) => announce(tx, post, now),
                None => Ok(()),
            }
        })
    }

    /// The direct line of the agent that this session runs.
    pub fn own_line(&self, session: &SessionId) -> Result<i64> {
        self.read(|db| {
            let agent = agent_of(db, session)?;
            Ok(db
                .prepare_cached("SELECT id FROM conversations WHERE agent_id = ?1")?
                .query_row([agent.as_str()], |r| r.get(0))?)
        })
    }

    /// Notes that a turn ended. When a post started it, the turn's answer joins that post's conversation, and answers
    /// every post there that this session has taken. A report that comes again finds those last words as the agent's own
    /// post, and changes nothing.
    pub fn end_turn(&self, session: &SessionId, ended: &Ended<'_>, now: i64) -> Result<()> {
        self.write(|tx| {
            let agent = agent_of(tx, session)?;
            let Some(mark) = ended.started_by else {
                return Ok(());
            };
            // Without `taken`, which comes first, there is nothing to answer.
            let started: Option<(i64, i64)> = tx
                .prepare_cached(
                    "SELECT s.conversation_id, d.taken_after FROM deliveries d JOIN posts s ON s.id = d.post_id
                     WHERE d.mark = ?1 AND d.agent_id = ?2 AND d.taken_at IS NOT NULL",
                )?
                .query_row(params![mark, agent.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            let Some((conversation, after)) = started else {
                return Ok(());
            };
            let own: Option<i64> = tx
                .prepare_cached(
                    "SELECT MAX(id) FROM posts
                     WHERE conversation_id = ?1 AND id > ?2 AND author_agent = ?3 AND text <> ''",
                )?
                .query_row(params![conversation, after, agent.as_str()], |r| r.get(0))?;
            let by = match answer(ended.how, ended.last_words, own) {
                Answer::None => return Ok(()),
                Answer::Posted(own) => own,
                Answer::Say { words, cut } => {
                    let words = if cut {
                        Cow::Owned(format!("{words}\n\n[Cut here. The session has the rest.]"))
                    } else {
                        Cow::Borrowed(words)
                    };
                    let post = NewPost {
                        text: &words,
                        change: None,
                        key: None,
                        origin: Origin::Captured,
                        audience: conversations::Audience::default(),
                    };
                    conversations::say(tx, conversation, &Actor::Agent(agent.clone()), &post, now)?
                }
            };
            let answered: Vec<i64> = tx
                .prepare_cached(
                    "UPDATE deliveries SET answer = ?4
                     WHERE agent_id = ?1 AND taken_by = ?2 AND answer IS NULL AND post_id < ?4
                       AND post_id IN (SELECT id FROM posts WHERE conversation_id = ?3)
                     RETURNING post_id",
                )?
                .query_map(
                    params![agent.as_str(), session.as_str(), conversation, by],
                    |r| r.get(0),
                )?
                .collect::<rusqlite::Result<_>>()?;
            tell_who_asked(tx, &agent, &answered, (after, by))?;
            answered.into_iter().try_for_each(|post| announce(tx, post, now))
        })
    }
}

/// Puts a skipper's answer `by` before its dockmaster, when one of the posts it answers is the dockmaster's.
fn tell_who_asked(
    tx: &Transaction<'_>,
    skipper: &AgentId,
    answered: &[i64],
    (after, by): (i64, i64),
) -> Result<()> {
    let Some(over) = fleet::dockmaster_over(tx, &Actor::Agent(skipper.clone()))? else {
        return Ok(());
    };
    let mut wrote = tx.prepare_cached("SELECT author_agent = ?2 FROM posts WHERE id = ?1")?;
    let mut asked = false;
    for post in answered {
        let by_it: Option<bool> = wrote.query_row(params![post, over.as_str()], |r| r.get(0))?;
        asked |= by_it == Some(true);
    }
    if !asked {
        return Ok(());
    }
    let since = tx
        .prepare_cached(
            "SELECT COALESCE(MAX(s.change IS NOT NULL), 0), COALESCE(MAX(d.post_id IS NOT NULL), 0)
             FROM posts s LEFT JOIN deliveries d ON d.post_id = s.id AND d.agent_id = ?3
             WHERE s.id > ?1 AND s.author_agent = ?2",
        )?
        .query_row(params![after, skipper.as_str(), over.as_str()], |r| {
            Ok(SinceAsked {
                moved: r.get(0)?,
                told: r.get(1)?,
            })
        })?;
    if dockmaster_hears_answer(since) {
        tx.prepare_cached("INSERT INTO deliveries (post_id, agent_id) VALUES (?1, ?2)")?
            .execute(params![by, over.as_str()])?;
    }
    Ok(())
}

fn agent_of(db: &Connection, session: &SessionId) -> Result<AgentId> {
    let agent: String = db
        .prepare_cached("SELECT agent_id FROM sessions WHERE id = ?1 AND ended_at IS NULL")?
        .query_row([session.as_str()], |r| r.get(0))
        .optional()?
        .ok_or_else(|| Refusal::forbidden("that session was ended"))?;
    AgentId::parse(&agent).map_err(|_| unreadable("an agent"))
}

fn handed(db: &Connection, post: i64, mark: String) -> Result<Handed> {
    type Raw = (i64, String, Option<String>, Option<Named>);
    let (conversation, text, change, author): Raw = db
        .prepare_cached(
            "SELECT conversation_id, text, change, author_kind, author_agent FROM posts WHERE id = ?1",
        )?
        .query_row([post], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, Named::from_row(r, 3)?))
        })?;
    let author = People::load(db, [author.as_ref()])?
        .maybe(author.as_ref())?
        .ok_or_else(|| unreadable("a post"))?;
    let conversation = conversations::by_id(db, conversation)?;
    Ok(Handed {
        mark,
        author,
        about: conversation.about,
        place: conversation.place,
        change: change
            .as_deref()
            .map(conversations::update_kind)
            .transpose()?,
        text,
    })
}

/// Tells the feed that a post's receipts changed.
fn announce(tx: &Transaction<'_>, post_id: i64, now: i64) -> Result<()> {
    let (conversation_id, place): (i64, String) = tx
        .prepare_cached(
            "SELECT c.id, c.place FROM posts s JOIN conversations c ON c.id = s.conversation_id WHERE s.id = ?1",
        )?
        .query_row([post_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let place = PlaceKey::parse(&place).map_err(|_| unreadable("a place"))?;
    let body = ChangeBody::Receipt {
        conversation_id,
        post_id,
    };
    changes::record(tx, now, &place, &body)
}
