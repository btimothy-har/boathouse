//! Docks, boats and their agents: only the records that tickets and conversations need to say who somebody is.

use crate::{Result, Store, conversations, people, places, unreadable};
use boathouse_domain::{Actor, AgentId, BoatId, Caller, DockId, PlaceKey, Refusal};
use rusqlite::{OptionalExtension, Transaction, params};

impl Store {
    /// Records a dock and its dockmaster.
    pub fn record_dock(
        &self,
        dock: &DockId,
        place: &PlaceKey,
        dockmaster: &AgentId,
        now: i64,
    ) -> Result<()> {
        self.write(|tx| {
            places::check_exists(tx, place)?;
            insert_dock(tx, dock, place, dockmaster, now)
        })
    }

    /// Records a boat and its skipper.
    pub fn record_boat(
        &self,
        boat: &BoatId,
        dock: &DockId,
        name: &str,
        skipper: &AgentId,
        now: i64,
    ) -> Result<()> {
        self.write(|tx| insert_boat(tx, boat, dock, name, skipper, now))
    }

    pub fn close_boat(&self, boat: &BoatId, now: i64) -> Result<()> {
        self.write(|tx| {
            tx.execute(
                "UPDATE boats SET closed_at = ?2 WHERE id = ?1 AND closed_at IS NULL",
                params![boat.as_str(), now],
            )?;
            Ok(())
        })
    }

    /// The place an agent works in. The person works in none.
    pub fn place_of(&self, caller: &Caller) -> Result<Option<PlaceKey>> {
        self.read(|db| caller.dock().map(|dock| place_of(db, dock)).transpose())
    }

    /// Who an agent is to the rules. Refused once its dock has ended or its boat is closed.
    pub fn caller_for_agent(&self, agent: &AgentId) -> Result<Caller> {
        self.read(|db| caller(db, agent))
    }
}

pub(crate) fn insert_dock(
    tx: &Transaction<'_>,
    dock: &DockId,
    place: &PlaceKey,
    dockmaster: &AgentId,
    now: i64,
) -> Result<()> {
    tx.execute(
        "INSERT INTO docks (id, place, created_at) VALUES (?1, ?2, ?3)",
        params![dock.as_str(), place.as_str(), now],
    )?;
    tx.execute(
        "INSERT INTO agents (id, kind, dock_id, created_at) VALUES (?1, 'dockmaster', ?2, ?3)",
        params![dockmaster.as_str(), dock.as_str(), now],
    )?;
    conversations::open_direct_line(tx, place, dockmaster, now)
}

pub(crate) fn insert_boat(
    tx: &Transaction<'_>,
    boat: &BoatId,
    dock: &DockId,
    name: &str,
    skipper: &AgentId,
    now: i64,
) -> Result<()> {
    tx.execute(
        "INSERT INTO boats (id, dock_id, name, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![boat.as_str(), dock.as_str(), name, now],
    )?;
    tx.execute(
        "INSERT INTO agents (id, kind, dock_id, boat_id, created_at) VALUES (?1, 'skipper', ?2, ?3, ?4)",
        params![skipper.as_str(), dock.as_str(), boat.as_str(), now],
    )?;
    conversations::open_direct_line(tx, &place_of(tx, dock)?, skipper, now)
}

pub(crate) fn caller(db: &rusqlite::Connection, agent: &AgentId) -> Result<Caller> {
    let person =
        people::find(db, agent)?.ok_or_else(|| Refusal::not_found("there is no such agent"))?;
    let (place, ended): (String, bool) = db
        .prepare_cached(
            "SELECT d.place, d.ended_at IS NOT NULL OR b.closed_at IS NOT NULL
             FROM agents a JOIN docks d ON d.id = a.dock_id LEFT JOIN boats b ON b.id = a.boat_id
             WHERE a.id = ?1",
        )?
        .query_row([agent.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .ok_or_else(|| unreadable("an agent"))?;
    if ended {
        return Err(Refusal::forbidden("your work here has been closed").into());
    }
    match people::holder(&person)? {
        boathouse_domain::Holder::Human => Err(unreadable("an agent")),
        boathouse_domain::Holder::Dockmaster { agent, dock } => {
            Ok(Caller::Dockmaster { agent, dock })
        }
        boathouse_domain::Holder::Skipper { agent, boat, dock } => Ok(Caller::Skipper {
            agent,
            boat,
            dock,
            place: PlaceKey::parse(&place).map_err(|_| unreadable("a place"))?,
        }),
    }
}

pub(crate) fn skipper_of(db: &rusqlite::Connection, boat: &BoatId) -> Result<AgentId> {
    let agent: String = db
        .prepare_cached("SELECT id FROM agents WHERE boat_id = ?1")?
        .query_row([boat.as_str()], |r| r.get(0))?;
    AgentId::parse(&agent).map_err(|_| unreadable("an agent"))
}

/// The dockmaster of an author who is a skipper.
pub(crate) fn dockmaster_over(
    db: &rusqlite::Connection,
    author: &Actor,
) -> Result<Option<AgentId>> {
    let Actor::Agent(skipper) = author else {
        return Ok(None);
    };
    let agent: Option<String> = db
        .prepare_cached(
            "SELECT m.id FROM agents a JOIN agents m ON m.dock_id = a.dock_id AND m.kind = 'dockmaster'
             WHERE a.id = ?1 AND a.kind = 'skipper'",
        )?
        .query_row([skipper.as_str()], |r| r.get(0))
        .optional()?;
    agent
        .map(|raw| AgentId::parse(&raw).map_err(|_| unreadable("an agent")))
        .transpose()
}

pub(crate) fn is_dockmaster(db: &rusqlite::Connection, agent: &AgentId) -> Result<bool> {
    Ok(db
        .prepare_cached("SELECT kind = 'dockmaster' FROM agents WHERE id = ?1")?
        .query_row([agent.as_str()], |r| r.get(0))?)
}

/// The dockmaster of the dock that is open over a place, if there is one.
pub(crate) fn dockmaster_of(db: &rusqlite::Connection, place: &str) -> Result<Option<AgentId>> {
    let agent: Option<String> = db
        .prepare_cached(
            "SELECT m.id FROM docks d JOIN agents m ON m.dock_id = d.id AND m.kind = 'dockmaster'
             WHERE d.place = ?1 AND d.ended_at IS NULL",
        )?
        .query_row([place], |r| r.get(0))
        .optional()?;
    agent
        .map(|raw| AgentId::parse(&raw).map_err(|_| unreadable("an agent")))
        .transpose()
}

/// The place a dock works in.
pub(crate) fn place_of(db: &rusqlite::Connection, dock: &DockId) -> Result<PlaceKey> {
    let place: String = db
        .prepare_cached("SELECT place FROM docks WHERE id = ?1")?
        .query_row([dock.as_str()], |r| r.get(0))
        .optional()?
        .ok_or_else(|| Refusal::not_found("there is no such dock"))?;
    PlaceKey::parse(&place).map_err(|_| unreadable("a place"))
}
