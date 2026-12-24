//! A board in memory. It holds tickets and applies what the rules decide, exactly as a store has to.

#![allow(dead_code)]

use boathouse_domain::tickets::{
    Action, AssignOutcome, AssignRequest, Assignment, BoatFacts, Change, Decision, Facts,
    QueueMove, Seen, Standing, Ticket, TicketNumber, TicketState, Undo, UpdateKind, arrange,
    assign, decide, release_at_session_end, text, undo_assignment, withdraw_assignment,
};
use boathouse_domain::{AgentId, BoatId, Caller, DockId, PlaceKey, Refusal};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub fn boat(n: u64) -> BoatId {
    BoatId::mint(n)
}

pub fn dockmaster_agent(dock: u64) -> AgentId {
    AgentId::mint(0xd0 + dock)
}

pub fn human() -> Caller {
    Caller::Human
}

pub fn dockmaster(dock: u64) -> Caller {
    Caller::Dockmaster {
        agent: dockmaster_agent(dock),
        dock: DockId::mint(dock),
    }
}

/// Boats 1 and 2 belong to dock 1, and boats 3 and 4 to dock 2.
pub fn skipper(n: u64) -> Caller {
    Caller::Skipper {
        agent: AgentId::mint(n),
        boat: boat(n),
        dock: dock_of(n),
        place: PlaceKey::parse("/work/repo").expect("a valid place"),
    }
}

fn dock_of(boat: u64) -> DockId {
    DockId::mint(boat.div_ceil(2))
}

struct Row {
    ticket: Ticket,
    parent: Option<TicketNumber>,
    /// The rank it had when it last left the queue.
    remembered: Option<u32>,
    kinds: Vec<UpdateKind>,
    last_finished_by: Option<BoatId>,
}

#[derive(Default)]
pub struct Board {
    rows: BTreeMap<TicketNumber, Row>,
    queue: Vec<TicketNumber>,
    withdrawals: HashMap<(TicketNumber, BoatId), i64>,
    closed_boats: BTreeSet<BoatId>,
    clock: i64,
}

impl Board {
    pub fn new() -> Self {
        Self::default()
    }

    /// The time the next action, withdrawal or refusal will see.
    pub fn next_time(&self) -> i64 {
        self.clock + 1
    }

    pub fn numbers(&self) -> Vec<TicketNumber> {
        self.rows.keys().copied().collect()
    }

    pub fn file(&mut self, _title: &str) -> TicketNumber {
        self.insert(None)
    }

    pub fn file_under(&mut self, _title: &str, parent: TicketNumber) -> TicketNumber {
        self.insert(Some(parent))
    }

    fn insert(&mut self, parent: Option<TicketNumber>) -> TicketNumber {
        let number = TicketNumber(u32::try_from(self.rows.len()).expect("small") + 1);
        let row = Row {
            ticket: Ticket {
                number,
                standing: Standing::New,
                assignment: None,
                assignments_made: 0,
            },
            parent,
            remembered: None,
            kinds: vec![UpdateKind::Filed],
            last_finished_by: None,
        };
        self.rows.insert(number, row);
        number
    }

    pub fn ready(&mut self, title: &str) -> TicketNumber {
        let number = self.file(title);
        self.act(&human(), number, Action::Promote { rank: None }, "")
            .expect("promote");
        number
    }

    pub fn held_by_boat_one(&mut self, title: &str) -> TicketNumber {
        let number = self.ready(title);
        self.act(&skipper(1), number, Action::Claim, "")
            .expect("claim");
        number
    }

    pub fn act(
        &mut self,
        caller: &Caller,
        number: TicketNumber,
        action: Action,
        raw: &str,
    ) -> Result<(), Refusal> {
        self.clock += 1;
        let facts = Facts {
            open_children: self
                .rows
                .values()
                .filter(|row| row.parent == Some(number))
                .filter(|row| row.ticket.standing.state() != TicketState::Closed)
                .map(|row| row.ticket.number)
                .collect(),
            withdrawn_from_caller: caller
                .boat()
                .is_some_and(|boat| self.withdrawals.contains_key(&(number, boat.clone()))),
            // The board knows no plans. The store's tests do.
            planned: false,
        };
        let words = text(raw)?;
        let ticket = &self.rows[&number].ticket;
        match decide(ticket, &facts, caller, action, &words, self.clock)? {
            Decision::Unchanged => {}
            Decision::Change(change) => {
                let row = self.rows.get_mut(&number).expect("exists");
                if change.kind == UpdateKind::Done {
                    row.last_finished_by = caller.boat().cloned();
                }
                self.apply(number, change);
            }
        }
        Ok(())
    }

    pub fn refused(
        &mut self,
        caller: &Caller,
        number: TicketNumber,
        action: Action,
        raw: &str,
    ) -> Refusal {
        self.act(caller, number, action, raw)
            .expect_err("this should be refused")
    }

    fn apply(&mut self, number: TicketNumber, change: Change) {
        let row = self.rows.get_mut(&number).expect("exists");
        if change.queue == QueueMove::Leave {
            let position = self.queue.iter().position(|n| *n == number);
            row.remembered = position.map(|p| u32::try_from(p).expect("small") + 1);
        }
        self.queue = arrange(&self.queue, number, row.remembered, change.queue);
        row.ticket.standing = change.standing;
        if !change.keeps_assignment {
            row.ticket.assignment = None;
        }
        row.kinds.push(change.kind);
    }

    pub fn assign(
        &mut self,
        caller: &Caller,
        number: TicketNumber,
        n: u64,
        seen: Option<&Seen>,
    ) -> Result<AssignOutcome, Refusal> {
        let target = BoatFacts {
            id: boat(n),
            dock: dock_of(n),
            open: !self.closed_boats.contains(&boat(n)),
            in_place: true,
        };
        let key = (number, boat(n));
        let row = self.rows.get_mut(&number).expect("exists");
        let request = AssignRequest {
            boat: &target,
            seen_holder: seen,
            last_finished_by: row.last_finished_by.as_ref(),
            withdrawn_at: self.withdrawals.get(&key).copied(),
        };
        let outcome = assign(&row.ticket, caller, request)?;
        if let AssignOutcome::Assigned(assigned) = &outcome {
            row.ticket.assignments_made = assigned.assignment.serial;
            row.ticket.assignment = Some(assigned.assignment.clone());
            self.withdrawals.remove(&key);
        }
        Ok(outcome)
    }

    pub fn undo(&mut self, number: TicketNumber, undo: &Undo) -> bool {
        let row = self.rows.get_mut(&number).expect("exists");
        let Some(undone) = undo_assignment(&row.ticket, undo) else {
            return false;
        };
        let assigned = row.ticket.assignment.take().map(|a: Assignment| a.boat);
        row.ticket.assignment = undone.assignment;
        if let (Some(boat), Some(at)) = (assigned, undone.withdrawn_at) {
            self.withdrawals.insert((number, boat), at);
        }
        true
    }

    pub fn withdraw(&mut self, caller: &Caller, number: TicketNumber) -> Result<(), Refusal> {
        self.clock += 1;
        let row = self.rows.get_mut(&number).expect("exists");
        if let Some(withdrawn) = withdraw_assignment(&row.ticket, caller)? {
            row.ticket.assignment = None;
            self.withdrawals
                .insert((number, withdrawn.boat), self.clock);
        }
        Ok(())
    }

    pub fn end_session(&mut self, boat: &BoatId) -> Vec<TicketNumber> {
        let held: Vec<TicketNumber> = self
            .rows
            .values()
            .filter(|row| row.ticket.standing.hold().and_then(|h| h.holder.boat()) == Some(boat))
            .map(|row| row.ticket.number)
            .collect();
        for number in &held {
            let change = release_at_session_end(&self.rows[number].ticket).expect("held");
            self.apply(*number, change);
        }
        held
    }

    pub fn close_boat(&mut self, n: u64) {
        self.closed_boats.insert(boat(n));
    }

    pub fn standing(&self, number: TicketNumber) -> &Standing {
        &self.rows[&number].ticket.standing
    }

    pub fn state(&self, number: TicketNumber) -> TicketState {
        self.standing(number).state()
    }

    pub fn hold_since(&self, number: TicketNumber) -> Option<i64> {
        self.standing(number).hold().map(|hold| hold.since)
    }

    pub fn assigned_boat(&self, number: TicketNumber) -> Option<BoatId> {
        let assignment = self.rows[&number].ticket.assignment.as_ref();
        assignment.map(|a| a.boat.clone())
    }

    pub fn kinds(&self, number: TicketNumber) -> &[UpdateKind] {
        &self.rows[&number].kinds
    }

    pub fn queue(&self) -> &[TicketNumber] {
        &self.queue
    }

    pub fn has_open_children(&self, number: TicketNumber) -> bool {
        self.rows.values().any(|row| {
            row.parent == Some(number) && row.ticket.standing.state() != TicketState::Closed
        })
    }
}
