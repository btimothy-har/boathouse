//! Floors, jobs and their agents: only the records that tickets and conversations need to say who somebody is.

use crate::{Result, Store, conversations, people, stored, unreadable, worksites};
use hopper_domain::fleet::JobLevel;
use hopper_domain::{AgentId, Caller, FloorId, JobId, Refusal, WorksiteKey};
use rusqlite::{OptionalExtension, Transaction, params};

impl Store {
    /// Records a floor and its foreman as they are given, for tests that need more floors than [`Store::open_floor`]
    /// allows in one worksite.
    pub fn record_floor(
        &self,
        floor: &FloorId,
        worksite: &WorksiteKey,
        foreman: &AgentId,
        now: i64,
    ) -> Result<()> {
        self.write(|tx| {
            worksites::check_exists(tx, worksite)?;
            insert_floor(tx, floor, worksite, foreman, now)
        })
    }

    /// Records a job of a certain floor and its operator, for the same tests.
    pub fn record_job(
        &self,
        job: &JobId,
        floor: &FloorId,
        name: &str,
        operator: &AgentId,
        now: i64,
    ) -> Result<()> {
        self.write(|tx| insert_job(tx, job, floor, (name, JobLevel::Default), operator, now))
    }

    /// The worksite an agent works in. The person works in none.
    pub fn worksite_of(&self, caller: &Caller) -> Result<Option<WorksiteKey>> {
        self.read(|db| {
            caller
                .floor()
                .map(|floor| worksite_of(db, floor))
                .transpose()
        })
    }

    /// Who an agent is to the rules. Refused once its floor has ended or its job is closed.
    pub fn caller_for_agent(&self, agent: &AgentId) -> Result<Caller> {
        self.read(|db| caller(db, agent))
    }
}

pub(crate) fn insert_floor(
    tx: &Transaction<'_>,
    floor: &FloorId,
    worksite: &WorksiteKey,
    foreman: &AgentId,
    now: i64,
) -> Result<()> {
    tx.execute(
        "INSERT INTO floors (id, worksite, created_at) VALUES (?1, ?2, ?3)",
        params![floor.as_str(), worksite.as_str(), now],
    )?;
    tx.execute(
        "INSERT INTO agents (id, kind, floor_id, created_at) VALUES (?1, 'foreman', ?2, ?3)",
        params![foreman.as_str(), floor.as_str(), now],
    )?;
    conversations::open_direct_line(tx, worksite, foreman, now)?;
    conversations::catch_up(tx, worksite, foreman, now)
}

pub(crate) fn insert_job(
    tx: &Transaction<'_>,
    job: &JobId,
    floor: &FloorId,
    (name, level): (&str, JobLevel),
    operator: &AgentId,
    now: i64,
) -> Result<()> {
    tx.execute(
        "INSERT INTO jobs (id, floor_id, name, level, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![job.as_str(), floor.as_str(), name, level.as_str(), now],
    )?;
    tx.execute(
        "INSERT INTO agents (id, kind, floor_id, job_id, created_at) VALUES (?1, 'operator', ?2, ?3, ?4)",
        params![operator.as_str(), floor.as_str(), job.as_str(), now],
    )?;
    conversations::open_direct_line(tx, &worksite_of(tx, floor)?, operator, now)
}

pub(crate) fn caller(db: &rusqlite::Connection, agent: &AgentId) -> Result<Caller> {
    let person =
        people::find(db, agent)?.ok_or_else(|| Refusal::not_found("there is no such agent"))?;
    let (worksite, ended): (String, bool) = db
        .prepare_cached(
            "SELECT d.worksite, d.ended_at IS NOT NULL OR b.closed_at IS NOT NULL
             FROM agents a JOIN floors d ON d.id = a.floor_id LEFT JOIN jobs b ON b.id = a.job_id
             WHERE a.id = ?1",
        )?
        .query_row([agent.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .ok_or_else(|| unreadable("an agent"))?;
    if ended {
        return Err(Refusal::forbidden("your work here has been closed").into());
    }
    match people::holder(&person)? {
        hopper_domain::Holder::Human => Err(unreadable("an agent")),
        hopper_domain::Holder::Foreman { agent, floor } => Ok(Caller::Foreman { agent, floor }),
        hopper_domain::Holder::Operator { agent, job, floor } => Ok(Caller::Operator {
            agent,
            job,
            floor,
            worksite: stored::worksite_key(&worksite)?,
        }),
    }
}

pub(crate) fn operator_of(db: &rusqlite::Connection, job: &JobId) -> Result<AgentId> {
    let agent: String = db
        .prepare_cached("SELECT id FROM agents WHERE job_id = ?1")?
        .query_row([job.as_str()], |r| r.get(0))?;
    stored::agent_id(&agent)
}

/// The foreman of an operator.
pub(crate) fn foreman_over(
    db: &rusqlite::Connection,
    operator: &AgentId,
) -> Result<Option<AgentId>> {
    let agent: Option<String> = db
        .prepare_cached(
            "SELECT m.id FROM agents a JOIN agents m ON m.floor_id = a.floor_id AND m.kind = 'foreman'
             WHERE a.id = ?1 AND a.kind = 'operator'",
        )?
        .query_row([operator.as_str()], |r| r.get(0))
        .optional()?;
    agent.map(|raw| stored::agent_id(&raw)).transpose()
}

pub(crate) fn is_foreman(db: &rusqlite::Connection, agent: &AgentId) -> Result<bool> {
    Ok(db
        .prepare_cached("SELECT kind = 'foreman' FROM agents WHERE id = ?1")?
        .query_row([agent.as_str()], |r| r.get(0))?)
}

/// The foreman of the floor that is open over a worksite, if there is one.
pub(crate) fn foreman_of(db: &rusqlite::Connection, worksite: &str) -> Result<Option<AgentId>> {
    let agent: Option<String> = db
        .prepare_cached(
            "SELECT m.id FROM floors d JOIN agents m ON m.floor_id = d.id AND m.kind = 'foreman'
             WHERE d.worksite = ?1 AND d.ended_at IS NULL",
        )?
        .query_row([worksite], |r| r.get(0))
        .optional()?;
    agent.map(|raw| stored::agent_id(&raw)).transpose()
}

/// The worksite a floor works in.
pub(crate) fn worksite_of(db: &rusqlite::Connection, floor: &FloorId) -> Result<WorksiteKey> {
    let worksite: String = db
        .prepare_cached("SELECT worksite FROM floors WHERE id = ?1")?
        .query_row([floor.as_str()], |r| r.get(0))
        .optional()?
        .ok_or_else(|| Refusal::not_found("there is no such floor"))?;
    stored::worksite_key(&worksite)
}
