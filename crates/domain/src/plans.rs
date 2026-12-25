//! A plan: the steps an operator works through, each checked by the server before the next one starts.
//!
//! One step is open at a time, the first that has not ended. What happens to a plan makes a new one from the old. Only
//! [`look`] can end a step as checked, and it takes what a checker said.

use crate::text::{at_most, filled};
use crate::tickets::{TicketNumber, words};
use crate::{Caller, FloorId, JobId, Refusal};
use std::fmt;

pub const MAX_TEXT: usize = 4000;
const MAX_STEPS: usize = 30;
const MAX_ENTRIES: usize = 30;
const MAX_BLOCKING: usize = 50;
const MAX_SUGGESTIONS: usize = 5;
/// From this look on, a plan whose checker still finds something wrong is held.
const LOOKS_ALONE: u32 = 3;

words!(
    /// What a step is for.
    StepKind {
        /// Finding out. Nothing checks it.
        Research = "research",
        Design = "design",
        Spec = "spec",
        Build = "build",
    }
);

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Plan {
    /// What the work is to achieve.
    pub goals: Vec<String>,
    pub tickets: Vec<TicketNumber>,
    /// In the order they are worked on.
    pub steps: Vec<Step>,
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub stage: Stage,
    /// How many checks and holds there were. It numbers them, so that a late answer never meets the wrong one.
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "stage", rename_all = "snake_case")
)]
pub enum Stage {
    /// The operator works on the open step, or answers what its checker found.
    Working,
    /// The server has the open step checked.
    Checking {
        check: u32,
    },
    /// It does not go on until the person or the foreman answers.
    Held {
        hold: u32,
        because: Reason,
    },
    /// Every step has ended.
    Finished,
    Stopped {
        why: String,
    },
}

/// Why a plan is held.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "kind", rename_all = "snake_case")
)]
pub enum Reason {
    /// The operator declined something that the checker says must be fixed.
    Declined,
    /// The checker still found something wrong after several looks.
    NotSettled,
    /// There is no result: the checker failed, or took too long.
    CheckFailed { why: String },
    /// The operator wants to change what it is measured by.
    ChangeAsked { change: Change },
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Step {
    pub kind: StepKind,
    pub goal: String,
    /// What its checker holds it to. Only research may have none.
    pub criteria: Vec<String>,
    /// The operator's own account of what it did.
    pub result: Option<String>,
    /// How often a checker has looked at it and said something.
    pub looks: u32,
    /// Something was done that no checker has seen.
    pub look_due: bool,
    pub items: Vec<Item>,
    /// Every check of it that came to an end, the oldest first. One that failed is among them.
    #[cfg_attr(feature = "serde", serde(default))]
    pub checks: Vec<Check>,
    /// How it ended. Steps after the open one have not.
    pub ended: Option<Ended>,
}

/// What one check took.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Check {
    pub number: u32,
    /// One entry for each model that worked on it. None when the engine did not say.
    pub used: Vec<Used>,
}

/// The tokens that one model read and wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Used {
    /// As the engine names it.
    pub model: String,
    /// What it read for the first time.
    pub input: u64,
    pub output: u64,
    /// What it read again from the provider's cache.
    pub cache_read: u64,
    /// What it read and the provider put into its cache.
    pub cache_write: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "how", rename_all = "snake_case")
)]
pub enum Ended {
    /// Research, which nothing checks.
    Unchecked,
    /// Its checker had nothing left that must be fixed.
    Passed,
    /// The person or the foreman let it pass as it was.
    Approved { by: Judge, text: String },
}

words!(
    /// Who answered a hold.
    Judge {
        Person = "person",
        Foreman = "foreman",
    }
);

words!(
    /// How a checker knows of a fault. Both kinds must be fixed.
    Seen {
        /// It ran something that showed the fault.
        Reproduced = "reproduced",
        /// It only read the code.
        Read = "read",
    }
);

/// How a fault shows.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Evidence {
    pub seen: Seen,
    /// What to run or to read, to see it.
    pub how: String,
}

/// Something a checker found. Its id says which kind it is: `B1` must be fixed, `S1` is a suggestion.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Item {
    pub id: ItemId,
    pub text: String,
    /// Suggestions have none, and neither has what was found before checkers were asked for it.
    #[cfg_attr(feature = "serde", serde(default))]
    pub evidence: Option<Evidence>,
    /// What a later look said about the fix.
    pub remark: Option<String>,
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub state: ItemState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "state", rename_all = "snake_case")
)]
pub enum ItemState {
    /// It waits for the operator's answer.
    Open,
    /// The operator says it did something about it.
    Fixed { answer: String },
    /// The operator says why it did nothing.
    Declined { answer: String },
    /// A later look agreed that it is fixed.
    Resolved,
    /// It was let pass as it is.
    Accepted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "String", into = "String")
)]
pub enum ItemId {
    Blocking(u32),
    Suggestion(u32),
}

impl ItemId {
    pub fn parse(raw: &str) -> Result<Self, Refusal> {
        let number = |digits: &str| {
            let digits_only =
                digits.bytes().all(|b| b.is_ascii_digit()) && !digits.starts_with('0');
            digits.parse().ok().filter(|_| digits_only)
        };
        let (letter, digits) = raw.split_at_checked(1).unwrap_or_default();
        match (letter, number(digits)) {
            ("B", Some(n)) => Ok(Self::Blocking(n)),
            ("S", Some(n)) => Ok(Self::Suggestion(n)),
            _ => Err(Refusal::invalid(
                "that is not an item's id, such as B1 or S1",
            )),
        }
    }

    fn is_blocking(self) -> bool {
        matches!(self, Self::Blocking(_))
    }
}

impl fmt::Display for ItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Blocking(n) => write!(f, "B{n}"),
            Self::Suggestion(n) => write!(f, "S{n}"),
        }
    }
}

impl TryFrom<String> for ItemId {
    type Error = Refusal;

    fn try_from(raw: String) -> Result<Self, Refusal> {
        Self::parse(&raw)
    }
}

impl From<ItemId> for String {
    fn from(id: ItemId) -> String {
        id.to_string()
    }
}

/// A step as somebody asks for it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct NewStep {
    pub kind: StepKind,
    pub goal: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub criteria: Vec<String>,
}

/// What the operator wants to be different, and why. What is absent stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct Change {
    pub reason: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub goals: Option<Vec<String>>,
    /// The whole new list for the open step.
    #[cfg_attr(feature = "serde", serde(default))]
    pub criteria: Option<Vec<String>>,
    /// All steps after the open one.
    #[cfg_attr(feature = "serde", serde(default))]
    pub later_steps: Option<Vec<NewStep>>,
}

/// What the operator says to an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemAnswer {
    Fixed,
    Declined,
}

/// The files when a step is ended, against those that the last check was about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Files {
    Seen,
    /// They are different, or nothing was checked yet.
    Unseen,
}

/// What came of a check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Reported(Report),
    /// Why there is no report, in words for the person.
    Failed(String),
}

/// Something that must be fixed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub wrong: String,
    pub evidence: Evidence,
}

/// What a checker says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Newly found, and must be fixed.
    pub blocking: Vec<Finding>,
    /// Only the first look may make them.
    pub suggestions: Vec<String>,
    /// One for each item that the operator says it fixed.
    pub fixes: Vec<Fix>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fix {
    pub item: ItemId,
    pub fixed: bool,
    pub remark: String,
}

/// How a hold is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The operator goes on, with the words as its direction.
    Continue,
    /// It is right as it is.
    Approve,
    /// It has to be done after all, or stays as it was.
    Refuse,
}

/// The operator of the job writes its plan. Nobody else does.
pub fn check_writes(caller: &Caller, job: &JobId) -> Result<(), Refusal> {
    match caller.job() {
        Some(own) if own == job => Ok(()),
        _ => Err(Refusal::forbidden(
            "only the job's own operator works on its plan",
        )),
    }
}

/// The person and the foreman of the job answer holds and stop plans.
pub fn check_judges(caller: &Caller, floor: &FloorId) -> Result<Judge, Refusal> {
    match caller {
        Caller::Human => Ok(Judge::Person),
        Caller::Foreman { floor: own, .. } if own == floor => Ok(Judge::Foreman),
        _ => Err(Refusal::forbidden(
            "only the person or the job's foreman may do that to a plan",
        )),
    }
}

/// Those who work with a plan may read it.
pub fn check_reads(caller: &Caller, job: &JobId, floor: &FloorId) -> Result<(), Refusal> {
    check_writes(caller, job).or_else(|_| check_judges(caller, floor).map(drop))
}

/// Makes a plan for tickets that the operator holds. `held` are the ones it does.
pub fn file(
    goals: &[String],
    tickets: &[TicketNumber],
    steps: &[NewStep],
    held: &[TicketNumber],
) -> Result<Plan, Refusal> {
    let mut own: Vec<TicketNumber> = Vec::new();
    for ticket in tickets {
        if !held.contains(ticket) {
            return Err(Refusal::conflict(format!(
                "you do not hold ticket {ticket}: claim it before you plan for it"
            )));
        }
        if !own.contains(ticket) {
            own.push(*ticket);
        }
    }
    if own.is_empty() {
        return Err(Refusal::invalid("name the tickets the plan is for"));
    }
    if steps.is_empty() {
        return Err(Refusal::invalid("a plan needs at least one step"));
    }
    Ok(Plan {
        goals: checked_goals(goals)?,
        tickets: own,
        steps: checked_steps(steps, 0)?,
        stage: Stage::Working,
        count: 0,
    })
}

impl Plan {
    /// Which step is worked on, unless all have ended.
    pub fn open_step(&self) -> Option<usize> {
        self.steps.iter().position(|step| step.ended.is_none())
    }

    pub fn is_over(&self) -> bool {
        matches!(self.stage, Stage::Finished | Stage::Stopped { .. })
    }

    /// Whether the open step's check covers all the plan has changed: it is the last one that builds something.
    pub fn is_last_build(&self) -> bool {
        self.open_step().is_some_and(|open| {
            let is_build = |step: &Step| step.kind == StepKind::Build;
            is_build(&self.steps[open]) && !self.steps[open + 1..].iter().any(is_build)
        })
    }

    /// The open step while the operator may work on it.
    fn working(&mut self) -> Result<&mut Step, Refusal> {
        match &self.stage {
            Stage::Working => {}
            Stage::Checking { .. } => {
                return Err(Refusal::conflict(
                    "this step is being checked: end your turn, and the result starts the next one",
                ));
            }
            Stage::Held { .. } => {
                return Err(Refusal::conflict(
                    "this plan is held: end your turn, and the answer starts the next one",
                ));
            }
            Stage::Finished | Stage::Stopped { .. } => {
                return Err(Refusal::conflict("this plan is over"));
            }
        }
        self.open()
    }

    fn open(&mut self) -> Result<&mut Step, Refusal> {
        self.steps
            .iter_mut()
            .find(|step| step.ended.is_none())
            .ok_or_else(|| Refusal::conflict("this plan has no open step"))
    }

    fn check(&mut self) {
        self.count += 1;
        self.stage = Stage::Checking { check: self.count };
    }

    fn hold(&mut self, because: Reason) {
        self.count += 1;
        self.stage = Stage::Held {
            hold: self.count,
            because,
        };
    }

    fn end_open(&mut self, how: Ended) -> Result<(), Refusal> {
        self.open()?.ended = Some(how);
        self.stage = match self.open_step() {
            Some(_) => Stage::Working,
            None => Stage::Finished,
        };
        Ok(())
    }
}

/// The operator answers items of the open step. All of them or none.
pub fn answer_items(
    plan: &Plan,
    answers: &[(ItemId, ItemAnswer, String)],
) -> Result<Plan, Refusal> {
    let mut plan = plan.clone();
    let step = plan.working()?;
    if answers.is_empty() {
        return Err(Refusal::invalid("name the items you answer"));
    }
    for (id, answer, text) in answers {
        let text = filled(text, MAX_TEXT, || {
            format!("say in 1 to {MAX_TEXT} characters what you did about {id}, or why nothing")
        })?;
        let item = step.items.iter_mut().find(|item| item.id == *id);
        let Some(item) = item else {
            return Err(Refusal::not_found(format!(
                "the open step has no item {id}: read_plan shows them"
            )));
        };
        if matches!(item.state, ItemState::Resolved | ItemState::Accepted) {
            return Err(Refusal::conflict(format!("{id} is settled already")));
        }
        item.state = match answer {
            ItemAnswer::Fixed => ItemState::Fixed { answer: text },
            ItemAnswer::Declined => ItemState::Declined { answer: text },
        };
        step.look_due |= id.is_blocking() && *answer == ItemAnswer::Fixed;
    }
    Ok(plan)
}

/// The operator says that the open step is done.
pub fn end_step(plan: &Plan, result: &str, files: Files) -> Result<Plan, Refusal> {
    let mut plan = plan.clone();
    let step = plan.working()?;
    let result = filled(result, MAX_TEXT, || {
        format!("say what you did in 1 to {MAX_TEXT} characters")
    })?;
    let open: Vec<String> = step
        .items
        .iter()
        .filter(|item| item.state == ItemState::Open)
        .map(|item| item.id.to_string())
        .collect();
    if !open.is_empty() {
        return Err(Refusal::conflict(format!(
            "answer {} first with answer_items",
            open.join(", ")
        )));
    }
    step.result = Some(result);
    step.look_due |= files == Files::Unseen && step.kind != StepKind::Research;
    if step.kind == StepKind::Research {
        plan.end_open(Ended::Unchecked)?;
    } else if step.items.iter().any(is_declined) {
        plan.hold(Reason::Declined);
    } else if step.look_due {
        plan.check();
    } else {
        plan.end_open(Ended::Passed)?;
    }
    Ok(plan)
}

/// Something that must be fixed and that the operator will not fix.
fn is_declined(item: &Item) -> bool {
    item.id.is_blocking() && matches!(item.state, ItemState::Declined { .. })
}

/// Takes what came of check number `check`. `None` when the plan does not wait for it any more.
///
/// A report that leaves anything in doubt counts as no report, and no report ever passes a step.
pub fn look(plan: &Plan, check: u32, outcome: &Outcome, used: &[Used]) -> Option<Plan> {
    if plan.stage != (Stage::Checking { check }) {
        return None;
    }
    let mut plan = plan.clone();
    let open = plan.open_step()?;
    plan.steps[open].checks.push(Check {
        number: check,
        used: used.to_vec(),
    });
    let mut after = plan.clone();
    let done = match outcome {
        Outcome::Reported(report) => take_report(&mut after, report),
        Outcome::Failed(why) => Err(why.clone()),
    };
    if let Err(why) = done {
        after = plan;
        after.hold(Reason::CheckFailed { why });
    }
    Some(after)
}

fn take_report(plan: &mut Plan, report: &Report) -> Result<(), String> {
    let step = plan.open().map_err(|e| e.message)?;
    for item in &mut step.items {
        let is_fixed = item.id.is_blocking() && matches!(item.state, ItemState::Fixed { .. });
        let mut said = report.fixes.iter().filter(|fix| fix.item == item.id);
        match (is_fixed, said.next(), said.next()) {
            (true, Some(fix), None) => {
                item.state = if fix.fixed {
                    ItemState::Resolved
                } else {
                    ItemState::Open
                };
                item.remark = Some(cut(&fix.remark)).filter(|remark| !remark.is_empty());
            }
            (true, None, _) => return Err(format!("The checker said nothing about {}", item.id)),
            (true, Some(_), Some(_)) => {
                return Err(format!("The checker said two things about {}", item.id));
            }
            // What it says about anything else was not asked for, and changes nothing.
            (false, ..) => {}
        }
    }
    let first = step.looks == 0;
    let suggestions = report.suggestions.iter().take(MAX_SUGGESTIONS);
    let blocking = report.blocking.iter();
    let blocking = blocking.map(|found| (&found.wrong, Some(&found.evidence)));
    let new = blocking.chain(suggestions.filter(|_| first).map(|text| (text, None)));
    for (text, evidence) in new {
        let is_blocking = evidence.is_some();
        let text = cut(text);
        if text.is_empty() {
            if is_blocking {
                return Err("The checker found something and did not say what".to_owned());
            }
            continue;
        }
        let same = |item: &&Item| item.id.is_blocking() == is_blocking;
        let number = step.items.iter().filter(same).count() as u32 + 1;
        step.items.push(Item {
            id: if is_blocking {
                ItemId::Blocking(number)
            } else {
                ItemId::Suggestion(number)
            },
            text,
            evidence: evidence.map(|evidence| Evidence {
                seen: evidence.seen,
                how: cut(&evidence.how),
            }),
            remark: None,
            state: ItemState::Open,
        });
    }
    let is_open = |item: &Item| item.state == ItemState::Open;
    let blocking = |item: &&Item| item.id.is_blocking();
    if step.items.iter().filter(blocking).count() > MAX_BLOCKING {
        return Err(format!("The checker found more than {MAX_BLOCKING} things"));
    }
    step.looks += 1;
    step.look_due = false;
    let (looks, any_open) = (step.looks, step.items.iter().any(is_open));
    if step.items.iter().filter(blocking).any(is_open) && looks >= LOOKS_ALONE {
        plan.hold(Reason::NotSettled);
    } else if any_open {
        plan.stage = Stage::Working;
    } else {
        plan.end_open(Ended::Passed).map_err(|e| e.message)?;
    }
    Ok(())
}

/// A checker's words, as long as we keep them.
fn cut(text: &str) -> String {
    text.trim().chars().take(MAX_TEXT).collect()
}

/// The person or the foreman answers hold number `hold`.
pub fn answer_hold(
    plan: &Plan,
    judge: Judge,
    hold: u32,
    verdict: Verdict,
    text: &str,
) -> Result<Plan, Refusal> {
    let mut plan = plan.clone();
    let because = match &plan.stage {
        Stage::Held { hold: now, because } if *now == hold => because.clone(),
        Stage::Held { .. } => {
            return Err(Refusal::conflict(
                "that hold was answered, and the plan is held for something else now: read it again",
            ));
        }
        _ => return Err(Refusal::conflict("this plan is not held any more")),
    };
    let text = at_most(text, MAX_TEXT, || {
        format!("an answer has at most {MAX_TEXT} characters")
    })?;
    let is_recheck = matches!(because, Reason::CheckFailed { .. }) && verdict == Verdict::Continue;
    if text.is_empty() && verdict != Verdict::Approve && !is_recheck {
        return Err(Refusal::invalid(
            "tell the operator what to do next, or why not",
        ));
    }
    let approved = Ended::Approved {
        by: judge,
        text: text.clone(),
    };
    let step = plan.open()?;
    match (because, verdict) {
        (Reason::Declined, Verdict::Approve) => {
            for item in step.items.iter_mut().filter(|item| is_declined(item)) {
                item.state = ItemState::Accepted;
            }
            if step.look_due {
                plan.check();
            } else {
                plan.end_open(approved)?;
            }
        }
        (Reason::Declined, Verdict::Refuse) => {
            for item in step.items.iter_mut().filter(|item| is_declined(item)) {
                item.state = ItemState::Open;
            }
            plan.stage = Stage::Working;
        }
        (Reason::NotSettled, Verdict::Approve) => {
            for item in &mut step.items {
                if item.state == ItemState::Open {
                    item.state = ItemState::Accepted;
                }
            }
            plan.end_open(approved)?;
        }
        (Reason::CheckFailed { .. }, Verdict::Approve) => {
            if judge == Judge::Foreman && text.is_empty() {
                return Err(Refusal::invalid(
                    "nothing has checked this step: say why it may pass, or continue has it checked again",
                ));
            }
            plan.end_open(approved)?;
        }
        (Reason::CheckFailed { .. }, Verdict::Continue) => plan.check(),
        (Reason::NotSettled, Verdict::Continue) => plan.stage = Stage::Working,
        (Reason::ChangeAsked { change }, Verdict::Approve) => {
            apply(&mut plan, &change)?;
            plan.stage = Stage::Working;
        }
        (Reason::ChangeAsked { .. }, Verdict::Refuse) => plan.stage = Stage::Working,
        (Reason::Declined | Reason::ChangeAsked { .. }, Verdict::Continue) => {
            return Err(Refusal::conflict("answer this hold with approve or refuse"));
        }
        (Reason::NotSettled | Reason::CheckFailed { .. }, Verdict::Refuse) => {
            return Err(Refusal::conflict(
                "answer this hold with approve or continue",
            ));
        }
    }
    Ok(plan)
}

/// The operator changes what is still ahead. What it is measured by right now changes only once somebody agrees.
pub fn change(plan: &Plan, wanted: &Change) -> Result<Plan, Refusal> {
    let mut plan = plan.clone();
    plan.working()?;
    let reason = filled(&wanted.reason, MAX_TEXT, || {
        format!("say in 1 to {MAX_TEXT} characters why the plan changes")
    })?;
    if (&wanted.goals, &wanted.criteria, &wanted.later_steps) == (&None, &None, &None) {
        return Err(Refusal::invalid("say what is to change"));
    }
    let mut changed = plan.clone();
    apply(&mut changed, wanted)?;
    if wanted.goals.is_none() && wanted.criteria.is_none() {
        return Ok(changed);
    }
    let change = Change {
        reason,
        ..wanted.clone()
    };
    plan.hold(Reason::ChangeAsked { change });
    Ok(plan)
}

fn apply(plan: &mut Plan, wanted: &Change) -> Result<(), Refusal> {
    if let Some(goals) = &wanted.goals {
        plan.goals = checked_goals(goals)?;
        plan.open()?.look_due = true;
    }
    if let Some(criteria) = &wanted.criteria {
        let step = plan.open()?;
        step.criteria = checked_criteria(step.kind, criteria)?;
        step.look_due = true;
    }
    if let Some(steps) = &wanted.later_steps {
        let kept = plan.open_step().map_or(plan.steps.len(), |open| open + 1);
        let later = checked_steps(steps, kept)?;
        let was_last_build = plan.is_last_build();
        let builds = |steps: &[Step]| steps.iter().any(|step| step.kind == StepKind::Build);
        let ahead = kept.saturating_sub(1);
        let had_one = builds(&plan.steps[ahead..]);
        plan.steps.truncate(kept);
        plan.steps.extend(later);
        // Or nothing would ever look at the whole of what was built.
        if had_one && builds(&plan.steps[..ahead]) && !builds(&plan.steps[ahead..]) {
            return Err(Refusal::conflict(
                "this plan has built something, so keep a build step: the last one has the whole change checked",
            ));
        }
        // Its check now covers the whole change, and an earlier look did not.
        if plan.is_last_build() && !was_last_build {
            plan.open()?.look_due = true;
        }
    }
    Ok(())
}

pub fn stop(plan: &Plan, why: &str) -> Result<Plan, Refusal> {
    if plan.is_over() {
        return Err(Refusal::conflict("this plan is over already"));
    }
    let why = filled(why, MAX_TEXT, || {
        format!("say in 1 to {MAX_TEXT} characters why it stops")
    })?;
    let mut plan = plan.clone();
    plan.stage = Stage::Stopped { why };
    Ok(plan)
}

/// Who made a plan go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mover {
    Operator,
    Checker,
    Judge(Judge, Verdict),
}

/// What Hopper tells the two agents who could not know. Whoever made the change has its answer already.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Notices {
    pub operator: Option<String>,
    pub foreman: Option<String>,
}

/// `job` is the name of the plan's job, and `text` what a judge said.
pub fn notices(before: &Plan, after: &Plan, by: Mover, job: &str, text: &str) -> Notices {
    let number = before.open_step().map_or(0, |open| open + 1);
    let ended = after.open_step() != before.open_step();
    let next = match &after.stage {
        Stage::Finished => "The plan is finished, so finish its tickets.".to_owned(),
        Stage::Checking { .. } => {
            "It is being checked. End your turn, and the result starts the next one.".to_owned()
        }
        Stage::Working if ended => {
            format!("Step {} is open: see read_plan.", number + 1)
        }
        Stage::Working => {
            "See read_plan, answer every open item with answer_items, and end the step again."
                .to_owned()
        }
        Stage::Held { .. } | Stage::Stopped { .. } => String::new(),
    };
    let operator = match (by, &after.stage) {
        (Mover::Operator, _) | (_, Stage::Held { .. } | Stage::Stopped { .. }) => None,
        (Mover::Checker, _) if ended => Some(format!("Step {number} passed its check. {next}")),
        (Mover::Checker, _) => Some(format!(
            "The check of step {number} found something. {next}"
        )),
        (Mover::Judge(judge, verdict), _) => {
            let who = match judge {
                Judge::Person => "The person",
                Judge::Foreman => "The foreman",
            };
            let did = match verdict {
                Verdict::Continue => "had the plan go on",
                Verdict::Approve => "approved",
                Verdict::Refuse => "refused",
            };
            let said = if text.is_empty() {
                String::new()
            } else {
                format!(" They said:\n\n{text}\n\n")
            };
            Some(format!("{who} {did} at step {number}.{said} {next}"))
        }
    };
    let foreman = match &after.stage {
        Stage::Held { because, .. } => {
            let why = match because {
                Reason::Declined => {
                    "its operator will not fix something that the checker says must be"
                }
                Reason::NotSettled => "the checker still finds something wrong",
                Reason::CheckFailed { .. } => "its check gave no result",
                Reason::ChangeAsked { .. } => "its operator asks to change what it is measured by",
            };
            Some(format!(
                "The plan of {job} is held at step {number}: {why}. See read_plan, look at the work, and answer \
                 with answer_hold. It waits for you and for nobody else."
            ))
        }
        _ => None,
    };
    Notices { operator, foreman }
}

/// Tells the operator that its plan was stopped.
pub fn stop_notice(judge: Judge, why: &str) -> String {
    let who = match judge {
        Judge::Person => "The person",
        Judge::Foreman => "The foreman",
    };
    format!("{who} stopped your plan. Go on without it, unless this says otherwise:\n\n{why}")
}

fn checked_goals(goals: &[String]) -> Result<Vec<String>, Refusal> {
    let goals = lines(goals, "goal")?;
    if goals.is_empty() {
        return Err(Refusal::invalid("say what the plan is to achieve"));
    }
    Ok(goals)
}

fn checked_criteria(kind: StepKind, criteria: &[String]) -> Result<Vec<String>, Refusal> {
    let criteria = lines(criteria, "criterion")?;
    if criteria.is_empty() && kind != StepKind::Research {
        return Err(Refusal::invalid(format!(
            "a {kind} step is checked, so it needs at least one criterion"
        )));
    }
    Ok(criteria)
}

/// `before` is how many steps stay in front of these.
fn checked_steps(steps: &[NewStep], before: usize) -> Result<Vec<Step>, Refusal> {
    if before + steps.len() > MAX_STEPS {
        return Err(Refusal::invalid(format!(
            "a plan has at most {MAX_STEPS} steps"
        )));
    }
    steps
        .iter()
        .map(|step| {
            Ok(Step {
                kind: step.kind,
                goal: line(&step.goal, "goal")?,
                criteria: checked_criteria(step.kind, &step.criteria)?,
                result: None,
                looks: 0,
                look_due: step.kind != StepKind::Research,
                items: Vec::new(),
                checks: Vec::new(),
                ended: None,
            })
        })
        .collect()
}

fn lines(all: &[String], what: &str) -> Result<Vec<String>, Refusal> {
    if all.len() > MAX_ENTRIES {
        return Err(Refusal::invalid(format!(
            "at most {MAX_ENTRIES} of each {what} fit in one list"
        )));
    }
    all.iter().map(|text| line(text, what)).collect()
}

fn line(text: &str, what: &str) -> Result<String, Refusal> {
    filled(text, MAX_TEXT, || {
        format!("a {what} has 1 to {MAX_TEXT} characters")
    })
}

#[cfg(test)]
#[path = "plans_tests.rs"]
mod tests;
