//! Where an agent stands, from Boathouse's own records.

use super::Running;
use crate::App;
use crate::answer::ApiError;
use boathouse_domain::plans::{ItemState, Reason, Stage};
use boathouse_domain::recap::{self, Section};
use boathouse_domain::tickets::TicketState;
use boathouse_domain::{AgentId, Caller, DockId, PlaceKey, deliveries};
use boathouse_engine::{Role, tools as offered};
use boathouse_protocol::{
    Agent, AgentState, BoatRef, ConversationKind, OpenAsk, Person, Plan, Ticket,
};
use boathouse_store::{EntrySearch, TicketFilter};

const BEFORE: &str = "Your conversation was shortened, or goes on in a new session. This is how things stand now, by \
                      Boathouse's records. Where you remember it differently, this is right.";
const AFTER_DOCKMASTER: &str = "What the person settled is in the tickets and the notes. Read a ticket again before you act on it.";
const AFTER_SKIPPER: &str = "Read your ticket and its posts again before you go on.";

/// `None` when there is nothing to say.
pub(super) fn of(app: &App, running: &Running) -> Result<Option<String>, ApiError> {
    let (sections, after) = match &running.caller {
        Caller::Dockmaster { agent, dock } => {
            let place = app.store.agent(agent)?.place;
            let who = (agent, dock, &place);
            (dockmaster(app, &running.caller, who)?, AFTER_DOCKMASTER)
        }
        Caller::Skipper { agent, place, .. } => {
            (skipper(app, &running.caller, agent, place)?, AFTER_SKIPPER)
        }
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

fn dockmaster(
    app: &App,
    caller: &Caller,
    (agent, dock, place): (&AgentId, &DockId, &PlaceKey),
) -> Result<Vec<Section>, ApiError> {
    let store = &app.store;
    let filter = TicketFilter {
        place: Some(place.clone()),
        ..TicketFilter::default()
    };
    let mut tickets = store.tickets(caller, &filter)?.tickets;
    // What is under way before what waits its turn. Within a state they keep their order.
    tickets.sort_by_key(|ticket| {
        std::cmp::Reverse(TicketState::ALL.iter().position(|s| *s == ticket.state))
    });
    let plans = store.plans(Some(place), None, false)?;
    let boats = app.crew.agents(Some(place), false)?;
    let boats = boats
        .iter()
        .filter_map(|agent| boat(agent, &tickets, &plans));

    let mut asks = store.open_asks()?;
    asks.retain(|ask| ask.conversation.place == *place);
    let asked = asks.iter().map(|ask| match name(&ask.post.author) {
        Some(boat) => format!("{boat} asks you {}", question(ask)),
        None => format!("you asked the person {}", question(ask)),
    });

    let held = plans.iter().rev().filter_map(|plan| {
        let Stage::Held { because, .. } = &plan.plan.stage else {
            return None;
        };
        let whose = name(&plan.skipper).unwrap_or_default();
        Some(format!(
            "{whose}, {}: {}",
            step(plan),
            held_because(because)
        ))
    });

    let notes = |standing_rules_only| {
        let search = EntrySearch {
            standing_rules_only,
            limit: Some(boathouse_domain::scratchpad::MAX_LIMIT),
            ..EntrySearch::default()
        };
        store.search_entries(caller, dock, &search)
    };
    let note = |entry: &boathouse_protocol::Entry| format!("[{}] {}", entry.id, entry.text);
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
        section("Boats", "list_boats", boats.collect()),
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

fn skipper(
    app: &App,
    caller: &Caller,
    agent: &AgentId,
    place: &PlaceKey,
) -> Result<Vec<Section>, ApiError> {
    let store = &app.store;
    let filter = TicketFilter {
        place: Some(place.clone()),
        ..TicketFilter::default()
    };
    let me = store.agent(agent)?.person;
    let mine =
        |boat: &BoatRef| matches!(&me, Person::Skipper { boat: own, .. } if own.id == boat.id);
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
        .map(|ask| format!("you asked your dockmaster {}", question(ask)));
    Ok(vec![
        section("Your tickets", "read_ticket", own.collect()),
        section("Your plan", "read_plan", plan),
        section("Questions without an answer", "read_posts", asks.collect()),
    ])
}

fn name(person: &Person) -> Option<&str> {
    match person {
        Person::Skipper { boat, .. } => Some(&boat.name),
        Person::Human | Person::Program | Person::Dockmaster { .. } => None,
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
        (None, None, Some(boat)) => format!(", assigned to {}", boat.name),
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

fn boat(agent: &Agent, tickets: &[Ticket], plans: &[Plan]) -> Option<String> {
    let name = name(&agent.person)?;
    let state = match &agent.state {
        AgentState::Starting => "is starting",
        AgentState::Idle | AgentState::Done => "is idle",
        AgentState::Working => "is working",
        AgentState::Blocked { .. } => "waits at a dialog in its terminal",
        AgentState::Failed { .. } => "failed",
        AgentState::Unknown => "cannot be seen right now",
        AgentState::Ended { .. } => "has ended",
        AgentState::Closed { .. } => return None,
    };
    let of = |which: &dyn Fn(&Ticket) -> bool| {
        let numbers = tickets
            .iter()
            .filter(|t| which(t))
            .map(|t| t.number.to_string());
        numbers.collect::<Vec<_>>().join(" ")
    };
    let holds = of(&|t| t.holder.as_ref() == Some(&agent.person));
    let assigned = of(&|t| t.assigned_to.as_ref().is_some_and(|boat| boat.name == name));
    let holds = match holds.as_str() {
        "" => "holds no ticket".to_owned(),
        holds => format!("holds {holds}"),
    };
    let assigned = match assigned.as_str() {
        "" => String::new(),
        assigned => format!(", was assigned {assigned}"),
    };
    let plan = plans.iter().find(|plan| plan.skipper == agent.person);
    let plan = plan.map_or(String::new(), |plan| {
        format!("; its plan is {}", stands(&plan.plan.stage))
    });
    Some(format!("{name} {state}, {holds}{assigned}{plan}"))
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
            "held, because its skipper declined what the checker wants fixed".into()
        }
        Reason::NotSettled => {
            "held, because the checker still finds something after several looks".into()
        }
        Reason::CheckFailed { why } => format!("held, because the check gave no result: {why}"),
        Reason::ChangeAsked { .. } => "held, because its skipper wants to change the plan".into(),
    }
}
