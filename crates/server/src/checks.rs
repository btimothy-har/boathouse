//! Runs the checks of Blueprints. A checker is one question to the engine, in the job's own working copy. It gets no
//! credential: its answer comes back here, and only this hands it to the store.

use crate::answer::ApiError;
use crate::crew::Crew;
use crate::engines::{Runs, Work};
use crate::now;
use hopper_domain::blueprints::{
    Change, Evidence, Finding, Fix, Item, ItemAnswer, ItemId, ItemState, NewStep, Outcome, Report,
    Seen, Stage, Used,
};
use hopper_domain::tickets::TicketNumber;
use hopper_domain::{AgentId, Caller, Refusal};
use hopper_engine::Once;
use hopper_protocol::{ActOnBlueprint, Blueprint, Person};
use hopper_store::{CopyRecord, DueCheck, StoreError};
use serde::Deserialize;
use serde_json::{Value, json};
use std::fmt::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

const RULES: &str = include_str!("../prompts/checker.md");
/// How many changed files a checker is told by name. It can list them all itself.
const MOST_NAMED: usize = 200;
/// How long to wait before the store is asked again to take a result.
const PAUSE: Duration = Duration::from_secs(5);

impl Crew {
    fn copy_of(&self, operator: &AgentId) -> Result<CopyRecord, ApiError> {
        let copy = self.store.agent(operator)?.copy;
        Ok(copy.ok_or_else(|| Refusal::conflict("that job has no working copy yet"))?)
    }

    /// How the files in an operator's working copy are now.
    fn files_of(&self, operator: &AgentId) -> Result<String, ApiError> {
        let tree = self.machine.tree(&self.copy_of(operator)?);
        tree.map_err(unreadable)
    }

    pub fn file_blueprint(
        &self,
        who: &Caller,
        wanted: (&[String], &[TicketNumber], &[NewStep]),
    ) -> Result<Blueprint, ApiError> {
        let copy = self.copy_of(own(who)?)?;
        let read = |found: Result<String, String>| found.map_err(unreadable);
        let files = read(self.machine.tree(&copy))?;
        let base = read(self.machine.base(&copy))?;
        Ok(self
            .store
            .file_blueprint(who, wanted, (&files, &base), now())?)
    }

    pub fn answer_items(
        &self,
        who: &Caller,
        answers: &[(ItemId, ItemAnswer, String)],
    ) -> Result<Blueprint, ApiError> {
        Ok(self.store.answer_blueprint_items(who, answers, now())?)
    }

    pub fn change_blueprint(&self, who: &Caller, wanted: &Change) -> Result<Blueprint, ApiError> {
        Ok(self.store.change_blueprint(who, wanted, now())?)
    }

    pub fn end_step(self: &Arc<Self>, who: &Caller, result: &str) -> Result<Blueprint, ApiError> {
        let files = self.files_of(own(who)?)?;
        let blueprint = self.store.end_blueprint_step(who, result, &files, now())?;
        Ok(self.checking(blueprint))
    }

    pub fn act_on_blueprint(
        self: &Arc<Self>,
        who: &Caller,
        id: i64,
        wanted: &ActOnBlueprint,
    ) -> Result<Blueprint, ApiError> {
        let blueprint = self.store.blueprint(who, id)?;
        let files = match (wanted, &blueprint.operator) {
            // A blueprint can be stopped whatever became of its files.
            (ActOnBlueprint::Stop { .. }, _) => String::new(),
            (_, Person::Operator { agent_id, .. }) => self.files_of(agent_id)?,
            _ => return Err(ApiError::internal("a blueprint without an operator")),
        };
        let blueprint = self
            .store
            .act_on_blueprint(who, id, wanted, &files, now())?;
        Ok(self.checking(blueprint))
    }

    /// Runs the check that a blueprint has just begun to wait for.
    fn checking(self: &Arc<Self>, blueprint: Blueprint) -> Blueprint {
        if matches!(blueprint.blueprint.stage, Stage::Checking { .. }) {
            self.check_soon(blueprint.id);
        }
        blueprint
    }

    /// Checks that the last server did not finish are run again from the start.
    pub(crate) fn resume_checks(self: &Arc<Self>) -> Result<(), StoreError> {
        for due in self.store.due_checks()? {
            self.check_soon(due.blueprint.id);
        }
        Ok(())
    }

    fn check_soon(self: &Arc<Self>, blueprint: i64) {
        let crew = Arc::clone(self);
        std::thread::spawn(move || {
            let due = loop {
                match crew.store.due_check(blueprint) {
                    Ok(Some(due)) => break due,
                    Ok(None) | Err(StoreError::Refused(_)) => return,
                    Err(StoreError::Broken(_)) => std::thread::sleep(PAUSE),
                }
            };
            // A blueprint must never wait for a check that nobody runs any more, whatever went wrong with it.
            let mut used = Vec::new();
            let done = catch_unwind(AssertUnwindSafe(|| crew.check(&due, &mut used)))
                .unwrap_or_else(|_| Err("Hopper itself failed during the check".to_owned()));
            // A checker may try things out in the files, and none of it is the operator's work.
            let back = crew.machine.put_back(&due.copy, &due.end_tree);
            let outcome = back.and(done).unwrap_or_else(Outcome::Failed);
            let take = || {
                let at = now();
                crew.store.blueprint_checked(
                    blueprint,
                    due.check,
                    (&outcome, &used),
                    &due.end_tree,
                    at,
                )
            };
            while matches!(take(), Err(StoreError::Broken(_))) {
                std::thread::sleep(PAUSE);
            }
        });
    }

    /// An error is why there is no result. `used` learns what it took either way.
    fn check(&self, due: &DueCheck, used: &mut Vec<Used>) -> Result<Outcome, String> {
        let files = &due.end_tree;
        // A server that was killed during this check left what its checker tried.
        self.machine.put_back(&due.copy, files)?;
        let from = if due.blueprint.blueprint.is_last_build() {
            &due.start_tree
        } else {
            &due.step_tree
        };
        let changed = self.machine.changed(&due.copy, from, files)?;
        let path = Path::new(&due.copy.path);
        let worksite = &due.blueprint.worksite;
        let name = self.machine.engine_for(worksite, Work::Checker);
        let engine = self.machine.engine(&name)?.check()?.engine;
        let models = self.models(worksite, (&name, engine.as_ref()), Runs::Checker)?;
        let once = Once {
            prompt: prompt(&due.blueprint, (from, files), &changed),
            schema: schema(&due.blueprint),
            cwd: Some(match &due.copy.subfolder {
                Some(sub) => path.join(sub),
                None => path.into(),
            }),
            limit: self.machine.check_limit(),
            models,
        };
        let answered = engine.run_once(&once);
        *used = answered.used;
        let answer = answered.answer.map_err(|e| e.to_string())?;
        let said: Said = serde_json::from_value(answer)
            .map_err(|_| "The checker's answer does not have the form that was asked for")?;
        let fixes = said.fixes.into_iter().filter_map(|fix| {
            // One that names nothing leaves its item unmentioned, and the rules see that.
            let item = ItemId::parse(&fix.item).ok()?;
            Some(Fix {
                item,
                fixed: fix.fixed,
                remark: fix.remark,
            })
        });
        let report = Report {
            blocking: said.blocking.into_iter().map(Finding::from).collect(),
            suggestions: said.suggestions,
            fixes: fixes.collect(),
        };
        Ok(Outcome::Reported(report))
    }
}

fn unreadable(why: String) -> ApiError {
    Refusal::conflict(format!("the working copy could not be read: {why}")).into()
}

fn own(who: &Caller) -> Result<&AgentId, ApiError> {
    match who {
        Caller::Operator { agent, .. } => Ok(agent),
        Caller::Human | Caller::Foreman { .. } => {
            Err(Refusal::forbidden("only an operator has a blueprint").into())
        }
    }
}

#[derive(Deserialize)]
struct Said {
    blocking: Vec<SaidOfFault>,
    suggestions: Vec<String>,
    fixes: Vec<SaidOfFix>,
}

#[derive(Deserialize)]
struct SaidOfFault {
    wrong: String,
    how_to_see: String,
    reproduced: bool,
}

impl From<SaidOfFault> for Finding {
    fn from(said: SaidOfFault) -> Self {
        let seen = if said.reproduced {
            Seen::Reproduced
        } else {
            Seen::Read
        };
        Self {
            wrong: said.wrong,
            evidence: Evidence {
                seen,
                how: said.how_to_see,
            },
        }
    }
}

#[derive(Deserialize)]
struct SaidOfFix {
    item: String,
    fixed: bool,
    remark: String,
}

fn schema(blueprint: &Blueprint) -> Value {
    let open = blueprint
        .blueprint
        .open_step()
        .map(|at| &blueprint.blueprint.steps[at]);
    let items = open.map_or(&[][..], |step| &step.items);
    let fixed = items.iter().filter(|item| said_fixed(item).is_some());
    let ids: Vec<String> = fixed.map(|item| item.id.to_string()).collect();
    let mut item = json!({"type": "string"});
    // Left open, a model writes the finding's text behind its id, and then nothing was said about it.
    if !ids.is_empty() {
        item["enum"] = json!(ids);
    }
    json!({
        "type": "object",
        "properties": {
            "blocking": {"type": "array", "items": {
                "type": "object",
                "properties": {
                    "wrong": {"type": "string"},
                    "how_to_see": {"type": "string"},
                    "reproduced": {"type": "boolean"},
                },
                "required": ["wrong", "how_to_see", "reproduced"],
                "additionalProperties": false,
            }},
            "suggestions": {"type": "array", "items": {"type": "string"}},
            "fixes": {"type": "array", "items": {
                "type": "object",
                "properties": {
                    "item": item,
                    "fixed": {"type": "boolean"},
                    "remark": {"type": "string"},
                },
                "required": ["item", "fixed", "remark"],
                "additionalProperties": false,
            }},
        },
        "required": ["blocking", "suggestions", "fixes"],
        "additionalProperties": false,
    })
}

/// The worker's words about a finding that the checker has to look at again.
fn said_fixed(item: &Item) -> Option<&str> {
    match (&item.id, &item.state) {
        (ItemId::Blocking(_), ItemState::Fixed { answer }) => Some(answer),
        _ => None,
    }
}

fn prompt(blueprint: &Blueprint, (from, to): (&str, &str), changed: &[String]) -> String {
    let mut text = RULES.to_owned();
    let mut part = |title: &str, body: String| {
        if !body.is_empty() {
            write!(text, "\n# {title}\n\n{}\n", body.trim_end()).expect("a string");
        }
    };
    let list = |all: &[String]| all.iter().map(|one| format!("- {one}\n")).collect();
    let whole = blueprint.blueprint.is_last_build();
    let blueprint = &blueprint.blueprint;
    let Some(open) = blueprint.open_step() else {
        return text;
    };
    let step = &blueprint.steps[open];
    let items = |wanted: fn(&Item) -> Option<String>| -> String {
        step.items.iter().filter_map(wanted).collect()
    };
    part(
        "Earlier findings that are said to be fixed",
        items(|item| {
            let answer = said_fixed(item)?;
            let how = item.evidence.as_ref().map(|evidence| &evidence.how);
            let how = how.filter(|how| !how.is_empty());
            let how = how.map_or(String::new(), |how| format!("\n  To see it: {how}"));
            Some(format!(
                "- {}: {}{how}\n  The worker says: {answer}\n",
                item.id, item.text
            ))
        }),
    );
    part(
        "Settled already, so do not raise these again",
        items(|item| match &item.state {
            ItemState::Declined { .. } | ItemState::Accepted | ItemState::Resolved => {
                Some(format!("- {}\n", item.text))
            }
            _ => None,
        }),
    );
    part(
        "What the whole blueprint is to achieve",
        list(&blueprint.goals),
    );
    part(
        "The step",
        format!(
            "Step {} of {}, a {} step: {}",
            open + 1,
            blueprint.steps.len(),
            step.kind,
            step.goal
        ),
    );
    part("Its criteria", list(&step.criteria));
    if whole {
        part(
            "What this check covers",
            "This is the last step that builds something, so check everything the blueprint has changed, against its \
             goals too, and run all the tests."
                .to_owned(),
        );
    }
    let more = changed.len().saturating_sub(MOST_NAMED);
    let mut files: String = list(&changed[..changed.len() - more]);
    if more > 0 {
        writeln!(files, "- and {more} more").expect("a string");
    }
    if files.is_empty() {
        files.push_str("No file is different.\n");
    }
    part(
        "The change",
        format!(
            "See it with `git diff {from} {to}`. It holds what is not committed too. The files are as they are in this \
             folder now.\n\n{files}"
        ),
    );
    part(
        "What the worker says about the step",
        step.result.clone().unwrap_or_default(),
    );
    text
}
