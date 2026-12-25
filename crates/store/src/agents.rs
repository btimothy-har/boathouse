//! The life of an agent: opened, run, ended, run again and closed. What it is doing right now is not kept here, since
//! only the machine it runs on knows.

use crate::tickets::{refs, release_held, withdraw_all};
use crate::{Result, Store, changes, fleet, news, places, sessions, unreadable};
use crate::{people, plans};
use boathouse_domain::deliveries::News;
use boathouse_domain::fleet::{
    DOCKMASTER, Post, Trouble, boat_name, check_dock_may_close, check_runs,
};
use boathouse_domain::{AgentId, BoatId, Caller, DockId, PlaceKey, Refusal, SessionId};
use boathouse_protocol::{ChangeBody, Person, TicketRef};
use rusqlite::{Connection, OptionalExtension, Params, Row, Transaction, params};

/// A boat's own checkout. Everything that is needed to remove it again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyRecord {
    pub path: String,
    pub branch: String,
    /// The full ref that the branch was cut from.
    pub base: String,
    /// The folder in it that matches the place, when the place is a folder in a repository.
    pub subfolder: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Run {
    /// It was opened or is to run again, and has no session yet.
    Preparing,
    Running {
        session: SessionId,
        started_at: i64,
        /// Its adapter has called.
        opened: bool,
    },
    Ended {
        why: String,
        at: i64,
    },
    Closed {
        note: Option<String>,
        at: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentRecord {
    pub id: AgentId,
    pub person: Person,
    pub place: PlaceKey,
    pub conversation_id: i64,
    pub run: Run,
    pub holds: Vec<TicketRef>,
    pub copy: Option<CopyRecord>,
    pub created_at: i64,
}

const RECORD: &str = "
SELECT a.id, d.place, c.id, a.created_at,
    b.copy_path, b.copy_branch, b.copy_base, b.copy_subfolder,
    COALESCE(b.closed_at, d.ended_at), a.closed_note,
    s.id, s.started_at, s.opened_at IS NOT NULL,
    a.ended_why, a.ended_at
FROM agents a
JOIN docks d ON d.id = a.dock_id
JOIN conversations c ON c.agent_id = a.id
LEFT JOIN boats b ON b.id = a.boat_id
LEFT JOIN sessions s ON s.agent_id = a.id AND s.ended_at IS NULL
";

fn copy(r: &Row<'_>) -> rusqlite::Result<Option<CopyRecord>> {
    let Some(path) = r.get(4)? else {
        return Ok(None);
    };
    Ok(Some(CopyRecord {
        path,
        branch: r.get(5)?,
        base: r.get(6)?,
        subfolder: r.get(7)?,
    }))
}

fn run(r: &Row<'_>) -> Result<Run> {
    if let Some(at) = r.get(8)? {
        return Ok(Run::Closed {
            note: r.get(9)?,
            at,
        });
    }
    if let Some(session) = r.get::<_, Option<String>>(10)? {
        return Ok(Run::Running {
            session: SessionId::parse(&session).map_err(|_| unreadable("a session"))?,
            started_at: r.get(11)?,
            opened: r.get(12)?,
        });
    }
    match r.get(13)? {
        Some(why) => Ok(Run::Ended {
            why,
            at: r.get(14)?,
        }),
        None => Ok(Run::Preparing),
    }
}

fn select(db: &Connection, which: &str, params: impl Params) -> Result<Vec<AgentRecord>> {
    let mut query = db.prepare_cached(&format!("{RECORD} {which}"))?;
    let mut rows = query.query(params)?;
    let mut found = Vec::new();
    while let Some(r) = rows.next()? {
        let raw: String = r.get(0)?;
        let id = AgentId::parse(&raw).map_err(|_| unreadable("an agent"))?;
        let place: String = r.get(1)?;
        found.push(AgentRecord {
            person: people::find(db, &id)?.ok_or_else(|| unreadable("an agent"))?,
            place: PlaceKey::parse(&place).map_err(|_| unreadable("a place"))?,
            conversation_id: r.get(2)?,
            created_at: r.get(3)?,
            copy: copy(r)?,
            run: run(r)?,
            holds: refs(db, "WHERE t.holder_agent = ?1", [id.as_str()])?,
            id,
        });
    }
    Ok(found)
}

pub(crate) fn one(db: &Connection, agent: &AgentId) -> Result<AgentRecord> {
    select(db, "WHERE a.id = ?1", [agent.as_str()])?
        .pop()
        .ok_or_else(|| Refusal::not_found("there is no such agent").into())
}

fn announce(tx: &Transaction<'_>, place: &PlaceKey, agent: &AgentId, now: i64) -> Result<()> {
    let body = ChangeBody::AgentChanged {
        agent_id: agent.clone(),
    };
    changes::record(tx, now, place, &body)
}

pub(crate) fn changed(tx: &Transaction<'_>, agent: &AgentId, now: i64) -> Result<()> {
    let record = one(tx, agent)?;
    announce(tx, &record.place, agent, now)
}

fn open_dock_of(db: &Connection, place: &PlaceKey) -> Result<Option<(DockId, AgentId)>> {
    let found: Option<(String, String)> = db
        .prepare_cached(
            "SELECT d.id, a.id FROM docks d JOIN agents a ON a.dock_id = d.id AND a.kind = 'dockmaster'
             WHERE d.place = ?1 AND d.ended_at IS NULL ORDER BY d.created_at LIMIT 1",
        )?
        .query_row([place.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    found
        .map(|(dock, agent)| {
            Ok((
                DockId::parse(&dock).map_err(|_| unreadable("a dock"))?,
                AgentId::parse(&agent).map_err(|_| unreadable("an agent"))?,
            ))
        })
        .transpose()
}

impl Store {
    /// Opens a dock over a place, with its dockmaster still to be started. The place's open dock answers as it is.
    /// The second part of the answer says whether it is new.
    pub fn open_dock(
        &self,
        caller: &Caller,
        place: &PlaceKey,
        (dock, dockmaster): (&DockId, &AgentId),
        now: i64,
    ) -> Result<(AgentRecord, bool)> {
        check_runs(caller, Post::Dockmaster)?;
        self.write(|tx| {
            places::check_exists(tx, place)?;
            if let Some((_, agent)) = open_dock_of(tx, place)? {
                return Ok((one(tx, &agent)?, false));
            }
            fleet::insert_dock(tx, dock, place, dockmaster, now)?;
            announce(tx, place, dockmaster, now)?;
            Ok((one(tx, dockmaster)?, true))
        })
    }

    /// Opens a boat in a place's dock, with its skipper still to be started.
    pub fn open_boat(
        &self,
        caller: &Caller,
        place: &PlaceKey,
        name: &str,
        (boat, skipper): (&BoatId, &AgentId),
        now: i64,
    ) -> Result<AgentRecord> {
        let name = boat_name(name)?;
        self.write(|tx| {
            places::check_exists(tx, place)?;
            let Some((dock, _)) = open_dock_of(tx, place)? else {
                return Err(Refusal::conflict("this place has no open dock: open one first").into());
            };
            check_runs(caller, Post::Skipper(&dock))?;
            let taken: bool = tx
                .prepare_cached(
                    "SELECT EXISTS (SELECT 1 FROM boats
                                    WHERE dock_id = ?1 AND closed_at IS NULL AND name = ?2 COLLATE NOCASE)",
                )?
                .query_row(params![dock.as_str(), name], |r| r.get(0))?;
            if taken {
                return Err(Refusal::conflict(
                    "an open boat in this place has that name already: choose another",
                )
                .into());
            }
            fleet::insert_boat(tx, boat, &dock, &name, skipper, now)?;
            announce(tx, place, skipper, now)?;
            one(tx, skipper)
        })
    }

    /// The agents by place, each dockmaster before its skippers. Closed ones only when asked for.
    pub fn agents(&self, place: Option<&PlaceKey>, closed: bool) -> Result<Vec<AgentRecord>> {
        self.read(|db| {
            select(
                db,
                "JOIN places p ON p.key = d.place
                 WHERE (?1 IS NULL OR d.place = ?1)
                   AND (?2 OR (d.ended_at IS NULL AND b.closed_at IS NULL))
                 ORDER BY p.label COLLATE NOCASE, p.key, d.created_at, d.id, a.kind, b.name COLLATE NOCASE, a.id",
                params![place.map(PlaceKey::as_str), closed],
            )
        })
    }

    /// An open boat's skipper or, by the word that agents use, the dockmaster of a place.
    pub fn agent_named(&self, place: &PlaceKey, name: &str) -> Result<AgentRecord> {
        let found = self.agents(Some(place), false)?.into_iter().find(|agent| {
            let known = match &agent.person {
                Person::Skipper { boat, .. } => &boat.name,
                _ => DOCKMASTER,
            };
            known.eq_ignore_ascii_case(name.trim())
        });
        found.ok_or_else(|| {
            Refusal::not_found("no open boat here has that name: list_boats shows them").into()
        })
    }

    pub fn agent(&self, agent: &AgentId) -> Result<AgentRecord> {
        self.read(|db| one(db, agent))
    }

    /// Keeps where a skipper's working copy is.
    pub fn keep_copy(&self, boat: &BoatId, copy: &CopyRecord, now: i64) -> Result<()> {
        self.write(|tx| {
            tx.execute(
                "UPDATE boats SET copy_path = ?2, copy_branch = ?3, copy_base = ?4, copy_subfolder = ?5 WHERE id = ?1",
                params![boat.as_str(), copy.path, copy.branch, copy.base, copy.subfolder],
            )?;
            changed(tx, &fleet::skipper_of(tx, boat)?, now)
        })
    }

    /// Notes that an agent does not run any more, or could not be started, and ends its session and credential. A closed
    /// agent stays closed.
    pub fn agent_ended(&self, agent: &AgentId, why: &str, now: i64) -> Result<()> {
        self.write(|tx| {
            let record = one(tx, agent)?;
            if matches!(record.run, Run::Closed { .. }) {
                return Ok(());
            }
            sessions::end_of(tx, agent, now)?;
            tx.execute(
                "UPDATE agents SET ended_why = ?2, ended_at = ?3 WHERE id = ?1",
                params![agent.as_str(), why, now],
            )?;
            tell_trouble(tx, &record, Trouble::Ended, why, now)?;
            announce(tx, &record.place, agent, now)
        })
    }

    /// Ends whatever run an agent has, so that it can be started again.
    pub fn run_again(&self, caller: &Caller, agent: &AgentId, now: i64) -> Result<AgentRecord> {
        self.write(|tx| {
            let record = one(tx, agent)?;
            check_runs(caller, post(&record)?)?;
            if matches!(record.run, Run::Closed { .. }) {
                return Err(Refusal::conflict("that agent was closed: open a new one").into());
            }
            sessions::end_of(tx, agent, now)?;
            tx.execute(
                "UPDATE agents SET ended_why = NULL, ended_at = NULL, told_of = NULL WHERE id = ?1",
                [agent.as_str()],
            )?;
            announce(tx, &record.place, agent, now)?;
            one(tx, agent)
        })
    }

    /// Whether an agent may be closed now. Asked before anything on the machine is taken away.
    pub fn check_may_close(&self, caller: &Caller, agent: &AgentId) -> Result<()> {
        self.read(|db| {
            let record = one(db, agent)?;
            check_runs(caller, post(&record)?)?;
            may_close(db, &record)
        })
    }

    /// Closes a boat, or a dock whose boats are closed. Its tickets go back to the queue, and nothing stays assigned to
    /// it. Closing it again changes nothing.
    pub fn close_agent(
        &self,
        caller: &Caller,
        agent: &AgentId,
        note: Option<&str>,
        now: i64,
    ) -> Result<AgentRecord> {
        self.write(|tx| {
            let record = one(tx, agent)?;
            check_runs(caller, post(&record)?)?;
            if matches!(record.run, Run::Closed { .. }) {
                return Ok(record);
            }
            may_close(tx, &record)?;
            release_held(tx, agent, now)?;
            sessions::end_of(tx, agent, now)?;
            match &record.person {
                Person::Skipper { boat, .. } => {
                    withdraw_all(tx, &boat.id, now)?;
                    plans::stop_with_boat(tx, &boat.id, now)?;
                    tx.execute(
                        "UPDATE boats SET closed_at = ?2 WHERE id = ?1",
                        params![boat.id.as_str(), now],
                    )?;
                }
                Person::Dockmaster { dock_id, .. } => {
                    tx.execute(
                        "UPDATE docks SET ended_at = ?2 WHERE id = ?1",
                        params![dock_id.as_str(), now],
                    )?;
                }
                Person::Human | Person::Program => return Err(unreadable("an agent")),
            }
            tx.execute(
                "UPDATE agents SET closed_note = ?2 WHERE id = ?1",
                params![agent.as_str(), note],
            )?;
            announce(tx, &record.place, agent, now)?;
            one(tx, agent)
        })
    }

    /// Announces that an agent is in another state. What state that is, the server knows.
    pub fn agent_changed(&self, agent: &AgentId, now: i64) -> Result<()> {
        self.write(|tx| changed(tx, agent, now))
    }

    /// Tells a skipper's dockmaster what keeps it from going on, unless that was the last thing it was told about it.
    /// `line` is what its terminal says.
    pub fn skipper_stopped(
        &self,
        agent: &AgentId,
        trouble: Trouble,
        line: &str,
        now: i64,
    ) -> Result<()> {
        self.write(|tx| tell_trouble(tx, &one(tx, agent)?, trouble, line, now))
    }

    /// Notes that an agent works, so that its dockmaster hears of the next trouble whatever it is.
    pub fn agent_works(&self, agent: &AgentId) -> Result<()> {
        self.write(|tx| {
            tx.prepare_cached(
                "UPDATE agents SET told_of = NULL WHERE id = ?1 AND told_of IS NOT NULL",
            )?
            .execute([agent.as_str()])?;
            Ok(())
        })
    }
}

/// Nobody is told about a dockmaster or a boat that was closed.
fn tell_trouble(
    tx: &Transaction<'_>,
    record: &AgentRecord,
    trouble: Trouble,
    line: &str,
    now: i64,
) -> Result<()> {
    let Person::Skipper { boat, .. } = &record.person else {
        return Ok(());
    };
    if matches!(record.run, Run::Closed { .. }) {
        return Ok(());
    }
    let is_new = tx.execute(
        "UPDATE agents SET told_of = ?2 WHERE id = ?1 AND told_of IS NOT ?2",
        params![record.id.as_str(), trouble.as_str()],
    )?;
    if is_new > 0
        && let Some(over) = fleet::dockmaster_over(tx, &record.id)?
    {
        let text = trouble.told(&boat.name, line);
        news::tell(tx, &over, News::Boat(trouble), &text, now)?;
    }
    Ok(())
}

fn post(record: &AgentRecord) -> Result<Post<'_>> {
    match &record.person {
        Person::Dockmaster { .. } => Ok(Post::Dockmaster),
        Person::Skipper { dock_id, .. } => Ok(Post::Skipper(dock_id)),
        Person::Human | Person::Program => Err(unreadable("an agent")),
    }
}

fn may_close(db: &Connection, record: &AgentRecord) -> Result<()> {
    let Person::Dockmaster { dock_id, .. } = &record.person else {
        return Ok(());
    };
    let open: u32 = db
        .prepare_cached("SELECT COUNT(*) FROM boats WHERE dock_id = ?1 AND closed_at IS NULL")?
        .query_row([dock_id.as_str()], |r| r.get(0))?;
    Ok(check_dock_may_close(open)?)
}
