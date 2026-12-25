//! Float plans. Every change loads the whole plan, lets `boathouse-domain` make the next one, writes that, and tells
//! whoever could not know.

use crate::conversations::{self, Audience, NewPost};
use crate::{CopyRecord, Result, Store, agents, changes, fleet, people, places, unreadable};
use boathouse_domain::deliveries::{News, Origin};
use boathouse_domain::plans::{
    self as rules, Change, Files, ItemAnswer, ItemId, Mover, NewStep, Outcome, Stage, Verdict,
};
use boathouse_domain::tickets::TicketNumber;
use boathouse_domain::{Actor, AgentId, BoatId, Caller, PlaceKey, Refusal};
use boathouse_protocol::{ActOnPlan, ChangeBody, Person, Plan};
use rusqlite::{Connection, OptionalExtension, Params, Transaction, params};

/// A plan with what the store keeps beside it.
pub(crate) struct Row {
    pub plan: Plan,
    skipper: AgentId,
    start_tree: String,
    step_tree: String,
    end_tree: Option<String>,
    seen_tree: Option<String>,
}

/// A check that the server has to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueCheck {
    pub plan: Plan,
    /// Its number, to come back with.
    pub check: u32,
    /// The files when the step began.
    pub step_tree: String,
    /// What the whole change of the plan is measured from.
    pub start_tree: String,
    /// The files that are to be checked.
    pub end_tree: String,
    pub copy: CopyRecord,
}

fn select(db: &Connection, which: &str, params: impl Params) -> Result<Vec<Row>> {
    let mut query = db.prepare_cached(&format!(
        "SELECT p.id, p.body, p.step_tree, p.created_at, p.updated_at, d.place, a.id, p.seen_tree,
                p.start_tree, p.end_tree
         FROM plans p JOIN boats b ON b.id = p.boat_id JOIN docks d ON d.id = b.dock_id
         JOIN agents a ON a.boat_id = b.id {which}"
    ))?;
    let mut rows = query.query(params)?;
    let mut found = Vec::new();
    while let Some(r) = rows.next()? {
        let (body, place, agent): (String, String, String) = (r.get(1)?, r.get(5)?, r.get(6)?);
        let skipper = AgentId::parse(&agent).map_err(|_| unreadable("an agent"))?;
        found.push(Row {
            plan: Plan {
                id: r.get(0)?,
                place: PlaceKey::parse(&place).map_err(|_| unreadable("a place"))?,
                skipper: people::find(db, &skipper)?.ok_or_else(|| unreadable("an agent"))?,
                plan: serde_json::from_str(&body).map_err(|_| unreadable("a plan"))?,
                created_at: r.get(3)?,
                updated_at: r.get(4)?,
            },
            skipper,
            step_tree: r.get(2)?,
            seen_tree: r.get(7)?,
            start_tree: r.get(8)?,
            end_tree: r.get(9)?,
        });
    }
    Ok(found)
}

fn load(db: &Connection, id: i64) -> Result<Row> {
    select(db, "WHERE p.id = ?1", [id])?
        .pop()
        .ok_or_else(|| Refusal::not_found("there is no such plan").into())
}

/// The plan of a boat that is not over.
pub(crate) fn open_of(db: &Connection, boat: &BoatId) -> Result<Option<Row>> {
    let open = "WHERE p.boat_id = ?1 AND p.stage IN ('working', 'checking', 'held')";
    Ok(select(db, open, [boat.as_str()])?.pop())
}

fn own_boat(caller: &Caller) -> Result<&BoatId> {
    let boat = caller.boat();
    Ok(boat.ok_or_else(|| Refusal::forbidden("only a skipper has a plan"))?)
}

/// The caller's own plan that is not over.
fn own(db: &Connection, caller: &Caller) -> Result<Row> {
    open_of(db, own_boat(caller)?)?
        .ok_or_else(|| Refusal::conflict("you have no open plan: file one with file_plan").into())
}

fn person(plan: &Plan) -> Result<(&str, &BoatId, &boathouse_domain::DockId)> {
    match &plan.skipper {
        Person::Skipper { boat, dock_id, .. } => Ok((&boat.name, &boat.id, dock_id)),
        _ => Err(unreadable("a plan")),
    }
}

fn stage(plan: &rules::Plan) -> &'static str {
    match plan.stage {
        Stage::Working => "working",
        Stage::Checking { .. } => "checking",
        Stage::Held { .. } => "held",
        Stage::Finished => "finished",
        Stage::Stopped { .. } => "stopped",
    }
}

fn written(plan: &rules::Plan) -> Result<String> {
    serde_json::to_string(plan).map_err(|_| unreadable("a plan"))
}

fn announce(tx: &Transaction<'_>, place: &PlaceKey, plan_id: i64, now: i64) -> Result<()> {
    changes::record(tx, now, place, &ChangeBody::PlanChanged { plan_id })
}

/// Writes the next plan. `tree` is how the files are now, and what the next step is measured from when one begins.
fn store(tx: &Transaction<'_>, row: &Row, next: &rules::Plan, tree: &str, now: i64) -> Result<()> {
    let begins = next.open_step() != row.plan.plan.open_step();
    let step = if begins { tree } else { &row.step_tree };
    let sent = matches!(next.stage, Stage::Checking { .. });
    let end = if sent {
        Some(tree)
    } else {
        row.end_tree.as_deref()
    };
    tx.prepare_cached(
        "UPDATE plans SET stage = ?2, body = ?3, step_tree = ?4, end_tree = ?5, updated_at = ?6
         WHERE id = ?1",
    )?
    .execute(params![
        row.plan.id,
        stage(next),
        written(next)?,
        step,
        end,
        now
    ])?;
    announce(tx, &row.plan.place, row.plan.id, now)
}

/// Tells an agent how a plan goes on, in its direct line.
fn tell(tx: &Transaction<'_>, agent: &AgentId, text: &str, now: i64) -> Result<()> {
    let line = conversations::direct_line(tx, agent)?;
    let post = NewPost {
        text,
        change: None,
        key: None,
        origin: Origin::Told(News::Plan),
        audience: Audience {
            addressed: Some(agent),
            ..Audience::default()
        },
    };
    conversations::say(tx, line, &Actor::Program, &post, now).map(drop)
}

fn go_on(
    tx: &Transaction<'_>,
    row: &Row,
    next: &rules::Plan,
    (by, text): (Mover, &str),
    tree: &str,
    now: i64,
) -> Result<Plan> {
    store(tx, row, next, tree, now)?;
    let (boat, ..) = person(&row.plan)?;
    let told = rules::notices(&row.plan.plan, next, by, boat, text);
    if let Some(text) = told.skipper {
        tell(tx, &row.skipper, &text, now)?;
    }
    if let Some(text) = told.dockmaster
        && let Some(over) = fleet::dockmaster_over(tx, &Actor::Agent(row.skipper.clone()))?
    {
        tell(tx, &over, &text, now)?;
    }
    Ok(load(tx, row.plan.id)?.plan)
}

/// A plan ends with its boat. Its skipper is gone, so nobody is told.
pub(crate) fn stop_with_boat(tx: &Transaction<'_>, boat: &BoatId, now: i64) -> Result<()> {
    if let Some(row) = open_of(tx, boat)? {
        let next = rules::stop(&row.plan.plan, "The boat was closed")?;
        store(tx, &row, &next, &row.step_tree, now)?;
    }
    Ok(())
}

impl Store {
    /// Files the caller's plan for tickets that it holds. `tree` is how its files are now, and `base` the commit that its
    /// branch started from. The whole change of a boat's first plan is measured from there, so that work done before
    /// the plan is seen too. A later plan goes on from what the checker of the last one saw.
    pub fn file_plan(
        &self,
        caller: &Caller,
        (goals, tickets, steps): (&[String], &[TicketNumber], &[NewStep]),
        (tree, base): (&str, &str),
        now: i64,
    ) -> Result<Plan> {
        let boat = own_boat(caller)?;
        self.write(|tx| {
            if open_of(tx, boat)?.is_some() {
                return Err(Refusal::conflict(
                    "you have a plan already: change it with change_plan, or ask your dockmaster to stop it",
                )
                .into());
            }
            let skipper = fleet::skipper_of(tx, boat)?;
            let record = agents::one(tx, &skipper)?;
            let held: Vec<TicketNumber> = record.holds.iter().map(|held| held.number).collect();
            let plan = rules::file(goals, tickets, steps, &held)?;
            // A stopped plan may have left work that nobody checked, so the next one starts where it did.
            let last: Option<String> = tx
                .query_row(
                    "SELECT iif(stage = 'finished', coalesce(seen_tree, start_tree), start_tree)
                     FROM plans WHERE boat_id = ?1 ORDER BY id DESC LIMIT 1",
                    [boat.as_str()],
                    |r| r.get(0),
                )
                .optional()?;
            let start = last.as_deref().unwrap_or(base);
            tx.execute(
                "INSERT INTO plans (boat_id, stage, body, start_tree, step_tree, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                params![boat.as_str(), stage(&plan), written(&plan)?, start, tree, now],
            )?;
            let id = tx.last_insert_rowid();
            announce(tx, &record.place, id, now)?;
            Ok(load(tx, id)?.plan)
        })
    }

    pub fn answer_plan_items(
        &self,
        caller: &Caller,
        answers: &[(ItemId, ItemAnswer, String)],
        now: i64,
    ) -> Result<Plan> {
        self.write(|tx| {
            let row = own(tx, caller)?;
            let next = rules::answer_items(&row.plan.plan, answers)?;
            go_on(tx, &row, &next, (Mover::Skipper, ""), &row.step_tree, now)
        })
    }

    /// Ends the open step of the caller's plan. When the plan is `checking` after it, the server has a check to run.
    pub fn end_plan_step(
        &self,
        caller: &Caller,
        result: &str,
        tree: &str,
        now: i64,
    ) -> Result<Plan> {
        self.write(|tx| {
            let row = own(tx, caller)?;
            let files = if row.seen_tree.as_deref() == Some(tree) {
                Files::Seen
            } else {
                Files::Unseen
            };
            let next = rules::end_step(&row.plan.plan, result, files)?;
            go_on(tx, &row, &next, (Mover::Skipper, ""), tree, now)
        })
    }

    pub fn change_plan(&self, caller: &Caller, wanted: &Change, now: i64) -> Result<Plan> {
        self.write(|tx| {
            let row = own(tx, caller)?;
            let next = rules::change(&row.plan.plan, wanted)?;
            go_on(tx, &row, &next, (Mover::Skipper, ""), &row.step_tree, now)
        })
    }

    /// Answers a hold, or stops the plan. `tree` is how the files are now, for the step that may begin with it.
    pub fn act_on_plan(
        &self,
        caller: &Caller,
        id: i64,
        wanted: &ActOnPlan,
        tree: &str,
        now: i64,
    ) -> Result<Plan> {
        self.write(|tx| {
            let row = load(tx, id)?;
            let (_, _, dock) = person(&row.plan)?;
            let judge = rules::check_judges(caller, dock)?;
            let before = &row.plan.plan;
            let (hold, verdict, text) = match wanted {
                ActOnPlan::Continue { hold, text } => (*hold, Verdict::Continue, text),
                ActOnPlan::Approve { hold, text } => (*hold, Verdict::Approve, text),
                ActOnPlan::Refuse { hold, text } => (*hold, Verdict::Refuse, text),
                ActOnPlan::Stop { text } => {
                    let next = rules::stop(before, text)?;
                    store(tx, &row, &next, tree, now)?;
                    let notice = rules::stop_notice(judge, text.trim());
                    tell(tx, &row.skipper, &notice, now)?;
                    return Ok(load(tx, id)?.plan);
                }
            };
            let next = rules::answer_hold(before, judge, hold, verdict, text)?;
            let by = (Mover::Judge(judge, verdict), text.trim());
            go_on(tx, &row, &next, by, tree, now)
        })
    }

    /// Takes what came of a check that the server ran. `None` when the plan does not wait for it any more.
    pub fn plan_checked(
        &self,
        id: i64,
        check: u32,
        outcome: &Outcome,
        tree: &str,
        now: i64,
    ) -> Result<Option<Plan>> {
        self.write(|tx| {
            let row = load(tx, id)?;
            let Some(next) = rules::look(&row.plan.plan, check, outcome) else {
                return Ok(None);
            };
            if matches!(outcome, Outcome::Reported(_)) {
                tx.prepare_cached("UPDATE plans SET seen_tree = ?2 WHERE id = ?1")?
                    .execute(params![id, tree])?;
            }
            go_on(tx, &row, &next, (Mover::Checker, ""), tree, now).map(Some)
        })
    }

    /// The check a plan waits for, if it waits for one.
    pub fn due_check(&self, id: i64) -> Result<Option<DueCheck>> {
        self.read(|db| due(db, load(db, id)?))
    }

    /// Every check that plans wait for, for a server that has just started.
    pub fn due_checks(&self) -> Result<Vec<DueCheck>> {
        self.read(|db| {
            let waiting = select(db, "WHERE p.stage = 'checking' ORDER BY p.id", [])?;
            let due = waiting.into_iter().map(|row| due(db, row));
            due.filter_map(Result::transpose).collect()
        })
    }

    pub fn plan(&self, caller: &Caller, id: i64) -> Result<Plan> {
        self.read(|db| {
            let row = load(db, id)?;
            let (_, boat, dock) = person(&row.plan)?;
            rules::check_reads(caller, boat, dock)?;
            Ok(row.plan)
        })
    }

    /// The newest plan of a skipper, over or not.
    pub fn plan_of(&self, caller: &Caller, skipper: &AgentId) -> Result<Plan> {
        let newest = "WHERE a.id = ?1 ORDER BY p.id DESC LIMIT 1";
        let found = self.read(|db| Ok(select(db, newest, [skipper.as_str()])?.pop()))?;
        match found {
            Some(row) => self.plan(caller, row.plan.id),
            None => Err(Refusal::not_found("that boat has filed no plan").into()),
        }
    }

    /// Those that are not over, the newest first, and then the others when `over` asks for them.
    pub fn plans(
        &self,
        place: Option<&PlaceKey>,
        skipper: Option<&AgentId>,
        over: bool,
    ) -> Result<Vec<Plan>> {
        self.read(|db| {
            if let Some(place) = place {
                places::check_exists(db, place)?;
            }
            let found = select(
                db,
                "WHERE (?1 IS NULL OR d.place = ?1) AND (?2 IS NULL OR a.id = ?2)
                   AND (?3 OR p.stage NOT IN ('finished', 'stopped'))
                 ORDER BY p.stage IN ('finished', 'stopped'), p.id DESC",
                params![
                    place.map(PlaceKey::as_str),
                    skipper.map(AgentId::as_str),
                    over
                ],
            )?;
            Ok(found.into_iter().map(|row| row.plan).collect())
        })
    }
}

fn due(db: &Connection, row: Row) -> Result<Option<DueCheck>> {
    let Stage::Checking { check } = row.plan.plan.stage else {
        return Ok(None);
    };
    let copy = agents::one(db, &row.skipper)?.copy;
    Ok(Some(DueCheck {
        check,
        copy: copy.ok_or_else(|| unreadable("a boat without a working copy"))?,
        start_tree: row.start_tree,
        end_tree: row
            .end_tree
            .ok_or_else(|| unreadable("a check without files"))?,
        step_tree: row.step_tree,
        plan: row.plan,
    }))
}
