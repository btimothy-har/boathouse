//! What waits for a foreman, and when it is told of it again. It hears of each thing once when that begins, and nobody
//! else is shown it. So whatever it leaves lying comes back to it.

use crate::fleet::Trouble;
use crate::tickets::TicketNumber;

/// How long something waits before a foreman is first reminded of it.
pub const REMIND_AFTER_MS: i64 = 600_000;

/// Something that goes on only when a foreman does something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Waiting {
    /// `hold` tells one hold of a plan from the next.
    Held {
        job: String,
        hold: u32,
    },
    /// An operator asked it in a post.
    Question {
        job: String,
        ticket: TicketNumber,
        post: i64,
    },
    Stopped {
        job: String,
        trouble: Trouble,
    },
}

impl Waiting {
    fn told(&self) -> String {
        match self {
            Self::Held { job, .. } => {
                format!("The plan of {job} is held: see read_plan, and answer with answer_hold.")
            }
            Self::Question { job, ticket, .. } => {
                format!("{job} asked you something in ticket {ticket}: answer there with post.")
            }
            Self::Stopped { job, trouble } => match trouble {
                Trouble::Ended => format!(
                    "The operator of {job} does not run, and it has work: use restart_job, or close the job and \
                     assign its ticket to another one."
                ),
                Trouble::Failed => format!(
                    "The last turn of the operator of {job} failed: write to it in its ticket, or use restart_job."
                ),
                Trouble::Waits => format!(
                    "Something at the terminal of the operator of {job} waits for an answer: see read_screen, and \
                     tell the person with ask_person if you have not."
                ),
                Trouble::Idle => format!(
                    "The operator of {job} has ended its turn with its ticket still open: tell it there what to do \
                     next."
                ),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Item {
    what: Waiting,
    since: i64,
    told: i64,
}

/// What waits for one foreman, since when, and when it last heard of each.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reminders(Vec<Item>);

impl Reminders {
    /// Takes in what waits now. What is new counts as told, since its beginning was.
    pub fn update(&mut self, waiting: Vec<Waiting>, now: i64) {
        let before = std::mem::take(&mut self.0);
        let known = |what: &Waiting| before.iter().find(|item| item.what == *what).cloned();
        self.0 = waiting
            .into_iter()
            .map(|what| {
                known(&what).unwrap_or(Item {
                    what,
                    since: now,
                    told: now,
                })
            })
            .collect();
    }

    /// What to tell the foreman now, if anything: everything that waits, once one thing is due. The time between two
    /// reminders doubles, since a foreman may have a reason to leave something for a while.
    pub fn due(&mut self, now: i64) -> Option<String> {
        let is_due = |item: &Item| now - item.told >= REMIND_AFTER_MS.max(item.told - item.since);
        if !self.0.iter().any(is_due) {
            return None;
        }
        let mut said = "This still waits for you, and for nobody else:\n".to_owned();
        for item in &mut self.0 {
            item.told = now;
            said.push_str("\n- ");
            said.push_str(&item.what.told());
        }
        said.push_str("\n\nWhat only the person can decide, ask them with ask_person.");
        Some(said)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: i64 = 60_000;

    fn held(hold: u32) -> Waiting {
        Waiting::Held {
            job: "swift".into(),
            hold,
        }
    }

    #[test]
    fn what_a_foreman_leaves_lying_comes_back_at_growing_intervals() {
        let mut reminders = Reminders::default();
        let told: Vec<i64> = (0..=200)
            .filter(|minute| {
                reminders.update(vec![held(1)], minute * MINUTE);
                reminders.due(minute * MINUTE).is_some()
            })
            .collect();
        assert_eq!(told, [10, 20, 40, 80, 160]);
    }

    #[test]
    fn something_new_starts_its_own_time_and_puts_nothing_else_off() {
        let mut reminders = Reminders::default();
        reminders.update(vec![held(1)], 0);
        let question = Waiting::Question {
            job: "heron".into(),
            ticket: TicketNumber(4),
            post: 9,
        };
        reminders.update(vec![held(1), question.clone()], 9 * MINUTE);
        let said = reminders.due(10 * MINUTE).expect("the hold is due");
        assert!(said.contains("plan of swift is held"), "{said}");
        assert!(
            said.contains("heron asked you something in ticket #4"),
            "{said}"
        );

        // The hold was answered, and the plan is held for something else.
        reminders.update(vec![held(2)], 11 * MINUTE);
        assert_eq!(reminders.due(20 * MINUTE), None);
        assert!(reminders.due(21 * MINUTE).is_some());
        reminders.update(vec![], 22 * MINUTE);
        assert_eq!(reminders.due(1000 * MINUTE), None);
    }

    #[test]
    fn a_reminder_says_what_to_do_about_each_trouble() {
        for (trouble, does) in [
            (Trouble::Ended, "restart_job"),
            (Trouble::Failed, "restart_job"),
            (Trouble::Waits, "ask_person"),
            (Trouble::Idle, "tell it there"),
        ] {
            let job = "swift".to_owned();
            let said = Waiting::Stopped { job, trouble }.told();
            assert!(said.contains("swift") && said.contains(does), "{said}");
        }
    }
}
