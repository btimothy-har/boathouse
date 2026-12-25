//! Who may open and close docks and boats, and what a boat may be called.

use crate::text::one_line;
use crate::{Caller, DockId, PlaceKey, Refusal};

const MAX_NAME: usize = 40;
/// What agents call the dockmaster where they name a boat otherwise.
pub const DOCKMASTER: &str = "dockmaster";

/// An agent that somebody wants to open, restart or close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Post<'a> {
    Dockmaster,
    /// The skipper of a boat of this dock.
    Skipper(&'a DockId),
}

/// The person runs every agent, and a dockmaster the boats of its own dock.
pub fn check_runs(caller: &Caller, agent: Post<'_>) -> Result<(), Refusal> {
    match (caller, agent) {
        (Caller::Human, _) => Ok(()),
        (Caller::Dockmaster { dock, .. }, Post::Skipper(of)) if dock == of => Ok(()),
        _ => Err(Refusal::forbidden(
            "only the person, and for a boat its dockmaster, may open, restart or close an agent",
        )),
    }
}

/// What an agent is up to, as far as the person is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// It works, starts, or cannot be seen right now.
    Busy,
    /// Its turn is over and nothing is wrong.
    AtRest,
    /// It does not go on without the person: something waits at its terminal, its turn failed or its program ended.
    Stuck,
}

/// Whether an agent waits for the person. One that is at rest does while it holds tickets, since a turn's end is not the
/// work's. It does not when it waits for something that is shown by itself or comes by itself: an answer to what it asked,
/// or to a held plan, or the result of a check.
pub fn waits_for_person(standing: Standing, holds_tickets: bool, waits_elsewhere: bool) -> bool {
    match standing {
        Standing::Busy => false,
        Standing::AtRest => holds_tickets && !waits_elsewhere,
        Standing::Stuck => true,
    }
}

/// A boat's name, as people and agents will see it.
pub fn boat_name(raw: &str) -> Result<String, Refusal> {
    let name = one_line(raw, MAX_NAME, || {
        format!("a boat's name is one line of 1 to {MAX_NAME} characters")
    })?;
    if name.eq_ignore_ascii_case(DOCKMASTER) {
        return Err(Refusal::invalid(format!(
            "no boat is called {DOCKMASTER}: agents know the dockmaster by that word"
        )));
    }
    Ok(name)
}

/// A dock closes after its boats, so that no skipper is left without one.
pub fn check_dock_may_close(open_boats: u32) -> Result<(), Refusal> {
    if open_boats == 0 {
        return Ok(());
    }
    Err(Refusal::conflict(format!(
        "this dock still has {open_boats} open boat(s): close them first"
    )))
}

/// How long the name of a terminal gets. What holds them allows 32, and this leaves room to tell two apart.
const LONGEST_NAME: usize = 27;

/// What an agent's terminal is called wherever terminals are listed: `boat-swift`, or `dock-` and the place's folder. It
/// is for reading. Two agents may come out with the same one, and nothing finds a terminal by it.
pub fn terminal_name(place: &PlaceKey, boat: Option<&str>) -> String {
    let (kind, what) = match boat {
        Some(name) => ("boat", name),
        None => ("dock", place.folder_name()),
    };
    let plain = |c: char| c.is_ascii_alphanumeric();
    let words = what.split(|c| !plain(c)).filter(|word| !word.is_empty());
    let mut name = words.fold(kind.to_owned(), |name, word| {
        format!("{name}-{}", word.to_ascii_lowercase())
    });
    name.truncate(LONGEST_NAME);
    name.trim_end_matches('-').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentId, BoatId, RefusalKind};

    #[test]
    fn a_terminal_has_a_name_to_read() {
        let place = PlaceKey::parse("/work/My.Repo_2").expect("a place");
        assert_eq!(terminal_name(&place, None), "dock-my-repo-2");
        for (boat, name) in [
            ("swift", "boat-swift"),
            (" Fix the  log-in! ", "boat-fix-the-log-in"),
            ("überall", "boat-berall"),
            ("船", "boat"),
            (
                "a very long name for one boat",
                "boat-a-very-long-name-for-o",
            ),
            ("twenty-one-letters-xx yes", "boat-twenty-one-letters-xx"),
        ] {
            assert_eq!(terminal_name(&place, Some(boat)), name);
            assert!(name.len() <= LONGEST_NAME);
        }
    }

    #[test]
    fn a_name_is_one_short_line() {
        assert_eq!(boat_name("  kestrel "), Ok("kestrel".into()));
        assert_eq!(boat_name(&"é".repeat(40)), Ok("é".repeat(40)));
        for bad in [
            "",
            "  ",
            "Dockmaster",
            "two\nlines",
            "a\u{1b}[2J",
            &"x".repeat(41),
        ] {
            assert_eq!(boat_name(bad).unwrap_err().kind, RefusalKind::Invalid);
        }
    }

    #[test]
    fn an_agent_waits_when_it_is_stuck_or_stopped_with_open_work() {
        for (holds, asks) in [(false, false), (false, true), (true, false), (true, true)] {
            assert!(!waits_for_person(Standing::Busy, holds, asks));
            assert!(waits_for_person(Standing::Stuck, holds, asks));
            let at_rest = waits_for_person(Standing::AtRest, holds, asks);
            assert_eq!(at_rest, holds && !asks);
        }
    }

    #[test]
    fn a_dockmaster_runs_the_boats_of_its_own_dock_only() {
        let (own, other) = (DockId::mint(1), DockId::mint(2));
        let dockmaster = Caller::Dockmaster {
            agent: AgentId::mint(1),
            dock: own.clone(),
        };
        let skipper = Caller::Skipper {
            agent: AgentId::mint(2),
            boat: BoatId::mint(1),
            dock: own.clone(),
            place: PlaceKey::parse("/work/repo").unwrap(),
        };
        let all = [Post::Dockmaster, Post::Skipper(&own), Post::Skipper(&other)];
        let may = |caller| all.map(|agent| check_runs(caller, agent).is_ok());
        assert_eq!(may(&Caller::Human), [true, true, true]);
        assert_eq!(may(&dockmaster), [false, true, false]);
        assert_eq!(may(&skipper), [false, false, false]);
    }

    #[test]
    fn a_dock_closes_after_its_boats() {
        assert_eq!(check_dock_may_close(0), Ok(()));
        let refused = check_dock_may_close(2).unwrap_err();
        assert_eq!(refused.kind, RefusalKind::Conflict);
    }
}
