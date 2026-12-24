//! Who may open and close docks and boats, and what a boat may be called.

use crate::text::one_line;
use crate::{Caller, Refusal};

const MAX_NAME: usize = 40;

/// Only the person opens, restarts and closes agents. A dockmaster will send boats out once it can.
pub fn check_runs_agents(caller: &Caller) -> Result<(), Refusal> {
    match caller {
        Caller::Human => Ok(()),
        Caller::Dockmaster { .. } | Caller::Skipper { .. } => Err(Refusal::forbidden(
            "only the person may open, restart or close an agent",
        )),
    }
}

/// A boat's name, as people and agents will see it.
pub fn boat_name(raw: &str) -> Result<String, Refusal> {
    one_line(raw, MAX_NAME, || {
        format!("a boat's name is one line of 1 to {MAX_NAME} characters")
    })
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentId, DockId, RefusalKind};

    #[test]
    fn a_name_is_one_short_line() {
        assert_eq!(boat_name("  kestrel "), Ok("kestrel".into()));
        assert_eq!(boat_name(&"é".repeat(40)), Ok("é".repeat(40)));
        for bad in ["", "  ", "two\nlines", "a\u{1b}[2J", &"x".repeat(41)] {
            assert_eq!(boat_name(bad).unwrap_err().kind, RefusalKind::Invalid);
        }
    }

    #[test]
    fn only_the_person_runs_agents() {
        assert_eq!(check_runs_agents(&Caller::Human), Ok(()));
        let dockmaster = Caller::Dockmaster {
            agent: AgentId::mint(1),
            dock: DockId::mint(1),
        };
        let refused = check_runs_agents(&dockmaster).unwrap_err();
        assert_eq!(refused.kind, RefusalKind::Forbidden);
        assert_eq!(check_dock_may_close(0), Ok(()));
        let refused = check_dock_may_close(2).unwrap_err();
        assert_eq!(refused.kind, RefusalKind::Conflict);
    }
}
