//! Where an agent stands, from Hopper's own records.

use super::Running;
use crate::App;
use crate::answer::ApiError;
use hopper_domain::fleet::{JobLevel, Status};
use hopper_domain::plans::{ItemState, Reason, Stage};
use hopper_domain::recap::{self, Section};
use hopper_domain::tickets::TicketState;
use hopper_domain::{AgentId, Caller, FloorId, WorksiteKey, deliveries};
use hopper_engine::{Role, tools as offered};
use hopper_protocol::{Agent, ConversationKind, JobRef, OpenAsk, Person, Plan, Ticket};
use hopper_store::{EntrySearch, TicketFilter};

const BEFORE: &str = "Your conversation was shortened, or goes on in a new session. This is how things stand now, by \
                      Hopper's records. Where you remember it differently, this is right.";
const AFTER_FOREMAN: &str = "What the person settled is in the tickets and the notes. Read a ticket again before you act on it.";
const AFTER_OPERATOR: &str = "Read your ticket and its posts again before you go on.";

/// `None` when there is nothing to say.
pub(super) fn of(app: &App, running: &Running) -> Result<Option<String>, ApiError> {
    let (sections, after) = match &running.caller {
        Caller::Foreman { agent, floor } => {
            let worksite = app.store.agent(agent)?.worksite;
            let who = (agent, floor, &worksite);
            (foreman(app, &running.caller, who)?, AFTER_FOREMAN)
        }
        Caller::Operator {
            agent, worksite, ..
        } => (
            operator(app, &running.caller, agent, worksite)?,
            AFTER_OPERATOR,
        ),
        Caller::Human => return Ok(None),
    };
    debug_assert!(
        sections
            .iter()
            .all(|section| is_offered(running.role(), section.tool))
    );
    Ok(recap::recap(BEFORE, &sections, after))
}

fn is_offered(role: Role, tool: &str) -> bool {
    offered::of(role).iter().any(|offered| offered.name == tool)
}

fn section(heading: &'static str, tool: &'static str, lines: Vec<String>) -> Section {
    Section {
        heading,
        tool,
        lines,
        more: 0,
    }
}

fn foreman(
    app: &App,
    caller: &Caller,
    (agent, floor, worksite): (&AgentId, &FloorId, &WorksiteKey),
) -> Result<Vec<Section>, ApiError> {
    let store = &app.store;
    let filter = TicketFilter {
        worksite: Some(worksite.clone()),
        ..TicketFilter::default()
    };
    let mut tickets = store.tickets(caller, &filter)?.tickets;
    // What is under way before what waits its turn. Within a state they keep their order.
    tickets.sort_by_key(|ticket| {
        std::cmp::Reverse(TicketState::ALL.iter().position(|s| *s == ticket.state))
    });
    let plans = store.plans(Some(worksite), None, false)?;
    let jobs = app.crew.jobs(worksite)?;
    let jobs = jobs
        .iter()
        .filter_map(|(agent, status)| job(agent, *status, &tickets, &plans));

    let mut asks = store.open_asks()?;
    asks.retain(|ask| ask.conversation.worksite == *worksite);
    let asked = asks.iter().map(|ask| match name(&ask.post.author) {
        Some(job) => format!("{job} asks you {}", question(ask)),
        None => format!("you asked the person {}", question(ask)),
    });

    let held = plans.iter().rev().filter_map(|plan| {
        let Stage::Held { because, .. } = &plan.plan.stage else {
            return None;
        };
        let whose = name(&plan.operator).unwrap_or_default();
        Some(format!(
            "{whose}, {}: {}",
            step(plan),
            held_because(because)
        ))
    });

    let notes = |standing_rules_only| {
        let search = EntrySearch {
            standing_rules_only,
            limit: Some(hopper_domain::scratchpad::MAX_LIMIT),
            ..EntrySearch::default()
        };
        store.search_entries(caller, floor, &search)
    };
    let note = |entry: &hopper_protocol::Entry| format!("[{}] {}", entry.id, entry.text);
    let rules = notes(true)?;
    let newest = notes(false)?;
    let news = store.unread(agent)?;
    let news = (!news.is_empty()).then(|| deliveries::count_line(&news));

    Ok(vec![
        Section {
            more: rules.more,
            ..section(
                "Standing rules",
                "search_notes",
                rules.entries.iter().map(note).collect(),
            )
        },
        section("Questions without an answer", "read_posts", asked.collect()),
        section("Held plans", "read_plan", held.collect()),
        section("Jobs", "list_jobs", jobs.collect()),
        section(
            "Tickets that are not closed",
            "list_tickets",
            tickets.iter().map(ticket).collect(),
        ),
        section("Not read yet", "read_posts", news.into_iter().collect()),
        Section {
            more: newest.more,
            ..section(
                "Newest notes",
                "search_notes",
                newest
                    .entries
                    .iter()
                    .filter(|e| !e.standing_rule)
                    .map(note)
                    .collect(),
            )
        },
    ])
}

fn operator(
    app: &App,
    caller: &Caller,
    agent: &AgentId,
    worksite: &WorksiteKey,
) -> Result<Vec<Section>, ApiError> {
    let store = &app.store;
    let filter = TicketFilter {
        worksite: Some(worksite.clone()),
        ..TicketFilter::default()
    };
    let me = store.agent(agent)?.person;
    let mine = |job: &JobRef| matches!(&me, Person::Operator { job: own, .. } if own.id == job.id);
    let tickets = store.tickets(caller, &filter)?.tickets;
    let own = tickets.iter().filter_map(|ticket| {
        let how = match ticket.state {
            _ if ticket.assigned_to.as_ref().is_some_and(mine) => {
                "assigned to you, not claimed yet"
            }
            TicketState::Claimed if ticket.holder.as_ref() == Some(&me) => "you hold it",
            TicketState::Blocked if ticket.holder.as_ref() == Some(&me) => {
                "you hold it, and it is blocked"
            }
            TicketState::Done if ticket.done_by.as_ref() == Some(&me) => "you finished it",
            _ => return None,
        };
        Some(format!(
            "ticket {} {}: {how}{}",
            ticket.number,
            ticket.title,
            links(ticket)
        ))
    });

    let mut plan = Vec::new();
    for filed in store.plans(None, Some(agent), false)? {
        let stage = match &filed.plan.stage {
            Stage::Held { because, .. } => held_because(because),
            stage => stands(stage).to_owned(),
        };
        plan.push(format!("{}: {stage}", step(&filed)));
        plan.push(format!("its goals: {}", filed.plan.goals.join("; ")));
        let open = filed.plan.open_step().map(|open| &filed.plan.steps[open]);
        let items = open.into_iter().flat_map(|open| &open.items);
        let items = items.filter(|item| matches!(item.state, ItemState::Open));
        plan.extend(items.map(|item| {
            let seen = item.evidence.as_ref().map(|evidence| evidence.seen);
            let seen = seen.map_or(String::new(), |seen| format!(" ({seen})"));
            format!("{}{seen} is not answered: {}", item.id, item.text)
        }));
    }

    let mut asks = store.open_asks()?;
    asks.retain(|ask| ask.post.author == me);
    let asks = asks
        .iter()
        .map(|ask| format!("you asked your foreman {}", question(ask)));
    Ok(vec![
        section("Your tickets", "read_ticket", own.collect()),
        section("Your plan", "read_plan", plan),
        section("Questions without an answer", "read_posts", asks.collect()),
    ])
}

fn name(person: &Person) -> Option<&str> {
    match person {
        Person::Operator { job, .. } => Some(&job.name),
        Person::Human | Person::Program | Person::Foreman { .. } => None,
    }
}

fn question(ask: &OpenAsk) -> String {
    match &ask.conversation.about {
        ConversationKind::Ticket { number, .. } => format!("in ticket {number}: {}", ask.post.text),
        ConversationKind::Channel { name, .. } => format!("in #{name}: {}", ask.post.text),
        ConversationKind::Direct { .. } => format!("in the direct line: {}", ask.post.text),
    }
}

fn ticket(ticket: &Ticket) -> String {
    let state = ticket.state.as_str();
    let who = match (&ticket.holder, &ticket.done_by, &ticket.assigned_to) {
        (Some(holder), _, _) => format!(", held by {}", name(holder).unwrap_or("the person")),
        (None, Some(by), _) => format!(", finished by {}", name(by).unwrap_or("the person")),
        (None, None, Some(job)) => format!(", assigned to {}", job.name),
        (None, None, None) => String::new(),
    };
    let labels = ticket
        .labels
        .iter()
        .map(|label| format!(", {}", label.name));
    let labels: String = labels.collect();
    let waits: Vec<String> = ticket.open_waits.iter().map(ToString::to_string).collect();
    let waits = match waits.as_slice() {
        [] => String::new(),
        waits => format!(", waits for {}", waits.join(" ")),
    };
    format!(
        "{} {state}{who}{waits}{labels}{}: {}",
        ticket.number,
        links(ticket),
        ticket.title
    )
}

fn links(ticket: &Ticket) -> String {
    match (&ticket.pull, &ticket.branch) {
        (Some(pull), _) => format!(", pull request {pull}"),
        (None, Some(branch)) => format!(", branch {branch}"),
        (None, None) => String::new(),
    }
}

fn job(agent: &Agent, status: Status, tickets: &[Ticket], plans: &[Plan]) -> Option<String> {
    let name = name(&agent.person)?;
    let status = status.as_str();
    let of = |which: &dyn Fn(&Ticket) -> bool| {
        let numbers = tickets
            .iter()
            .filter(|t| which(t))
            .map(|t| t.number.to_string());
        numbers.collect::<Vec<_>>().join(" ")
    };
    let holds = of(&|t| t.holder.as_ref() == Some(&agent.person));
    let assigned = of(&|t| t.assigned_to.as_ref().is_some_and(|job| job.name == name));
    let holds = match holds.as_str() {
        "" => "holds no ticket".to_owned(),
        holds => format!("holds {holds}"),
    };
    let assigned = match assigned.as_str() {
        "" => String::new(),
        assigned => format!(", was assigned {assigned}"),
    };
    let plan = plans.iter().find(|plan| plan.operator == agent.person);
    let plan = plan.map_or(String::new(), |plan| {
        format!("; its plan is {}", stands(&plan.plan.stage))
    });
    let level = match agent.level {
        None | Some(JobLevel::Default) => String::new(),
        Some(level) => format!(", level {level}"),
    };
    Some(format!("{name}: {status}{level}, {holds}{assigned}{plan}"))
}

fn step(plan: &Plan) -> String {
    let steps = plan.plan.steps.len();
    match plan.plan.open_step() {
        Some(open) => format!(
            "step {} of {steps} ({})",
            open + 1,
            plan.plan.steps[open].goal
        ),
        None => format!("the end of its {steps} steps"),
    }
}

fn stands(stage: &Stage) -> &'static str {
    match stage {
        Stage::Working => "being worked on",
        Stage::Checking { .. } => "being checked",
        Stage::Held { .. } => "held",
        Stage::Finished => "finished",
        Stage::Stopped { .. } => "stopped",
    }
}

fn held_because(reason: &Reason) -> String {
    match reason {
        Reason::Declined => {
            "held, because its operator declined what the checker wants fixed".into()
        }
        Reason::NotSettled => {
            "held, because the checker still finds something after several looks".into()
        }
        Reason::CheckFailed { why } => format!("held, because the check gave no result: {why}"),
        Reason::ChangeAsked { .. } => "held, because its operator wants to change the plan".into(),
    }
}
