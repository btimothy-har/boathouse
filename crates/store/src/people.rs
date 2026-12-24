use crate::{Result, unreadable};
use boathouse_domain::{Actor, AgentId, BoatId, DockId, Holder};
use boathouse_protocol::{BoatRef, Person};
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::collections::HashMap;

/// The two columns that say who wrote or holds something.
pub(crate) fn columns(actor: &Actor) -> (&'static str, Option<&str>) {
    match actor {
        Actor::Human => ("human", None),
        Actor::Program => ("program", None),
        Actor::Agent(id) => ("agent", Some(id.as_str())),
    }
}

/// Somebody named by those two columns, before the agent behind them is looked up.
#[derive(Debug, Clone)]
pub(crate) struct Named {
    kind: String,
    agent: Option<String>,
}

impl Named {
    /// Reads the two columns that start at `column`. `None` when nobody is named.
    pub fn from_row(row: &Row<'_>, column: usize) -> rusqlite::Result<Option<Self>> {
        let kind: Option<String> = row.get(column)?;
        let agent = row.get(column + 1)?;
        Ok(kind.map(|kind| Self { kind, agent }))
    }
}

/// Every agent, by id, for one answer that names many of them.
pub(crate) struct People(HashMap<String, Person>);

const AGENT: &str = "SELECT a.id, a.kind, a.dock_id, b.id, b.name FROM agents a LEFT JOIN boats b ON b.id = a.boat_id";

/// An agent's id, kind and dock, and its boat's id and name.
type AgentRow = (String, String, String, Option<(String, String)>);

fn agent(row: &Row<'_>) -> rusqlite::Result<AgentRow> {
    let boat = match row.get::<_, Option<String>>(3)? {
        Some(id) => Some((id, row.get(4)?)),
        None => None,
    };
    Ok((row.get(0)?, row.get(1)?, row.get(2)?, boat))
}

fn person(raw: AgentRow) -> Result<(String, Person)> {
    let (id, kind, dock, boat) = raw;
    let agent_id = AgentId::parse(&id).map_err(|_| unreadable("an agent"))?;
    let dock_id = DockId::parse(&dock).map_err(|_| unreadable("a dock"))?;
    let person = match (kind.as_str(), boat) {
        ("dockmaster", None) => Person::Dockmaster { agent_id, dock_id },
        ("skipper", Some((boat, name))) => Person::Skipper {
            agent_id,
            dock_id,
            boat: BoatRef {
                id: BoatId::parse(&boat).map_err(|_| unreadable("a boat"))?,
                name,
            },
        },
        _ => return Err(unreadable("an agent")),
    };
    Ok((id, person))
}

impl People {
    /// Loads the agents that `named` mentions, in one query.
    pub fn load<'a>(
        db: &Connection,
        named: impl IntoIterator<Item = Option<&'a Named>>,
    ) -> Result<Self> {
        let mut ids: Vec<&str> = named
            .into_iter()
            .flatten()
            .filter_map(|n| n.agent.as_deref())
            .collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.is_empty() {
            return Ok(Self(HashMap::new()));
        }
        let ids = serde_json::to_string(&ids).map_err(|_| unreadable("an agent"))?;
        let mut query = db.prepare_cached(&format!(
            "{AGENT} WHERE a.id IN (SELECT value FROM json_each(?1))"
        ))?;
        let rows = query.query_map([ids], agent)?;
        rows.map(|row| person(row?))
            .collect::<Result<_>>()
            .map(Self)
    }

    pub fn get(&self, named: &Named) -> Result<Person> {
        match (named.kind.as_str(), named.agent.as_deref()) {
            ("human", None) => Ok(Person::Human),
            ("program", None) => Ok(Person::Program),
            ("agent", Some(id)) => self
                .0
                .get(id)
                .cloned()
                .ok_or_else(|| unreadable("an agent")),
            _ => Err(unreadable("a person")),
        }
    }

    pub fn maybe(&self, named: Option<&Named>) -> Result<Option<Person>> {
        named.map(|n| self.get(n)).transpose()
    }
}

pub(crate) fn find(db: &Connection, id: &AgentId) -> Result<Option<Person>> {
    db.prepare_cached(&format!("{AGENT} WHERE a.id = ?1"))?
        .query_row(params![id.as_str()], agent)
        .optional()?
        .map(|raw| person(raw).map(|(_, person)| person))
        .transpose()
}

/// The holder a person is, in the rules' own words.
pub(crate) fn holder(person: &Person) -> Result<Holder> {
    match person {
        Person::Human => Ok(Holder::Human),
        Person::Program => Err(unreadable("a holder")),
        Person::Dockmaster { agent_id, dock_id } => Ok(Holder::Dockmaster {
            agent: agent_id.clone(),
            dock: dock_id.clone(),
        }),
        Person::Skipper {
            agent_id,
            dock_id,
            boat,
        } => Ok(Holder::Skipper {
            agent: agent_id.clone(),
            boat: boat.id.clone(),
            dock: dock_id.clone(),
        }),
    }
}
