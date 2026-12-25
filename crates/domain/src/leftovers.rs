//! Branches and worktrees that Boathouse and its agents make in the person's repository, and when they may go.

use crate::{BoatId, SessionId};

/// Something in a repository that stays there until somebody clears it away.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Thing {
    /// A local branch, by its short name.
    Branch(String),
    /// A linked worktree, by its path.
    Worktree(String),
    /// The ref that keeps the last commit of a deleted branch.
    Kept(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// It is there because Boathouse or an agent made it. Only these are ever cleared away.
    Made,
    Touched,
    Gone,
}

/// What happened to a thing, and who did it. Boathouse's own doing has no session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Touch {
    /// The main checkout of the repository.
    pub repository: String,
    pub thing: Thing,
    pub change: Change,
    pub boat: Option<BoatId>,
    pub session: Option<SessionId>,
    pub at: i64,
}

/// Whether nobody has touched a thing for so many days. With 0 days nothing is ever left over.
pub fn is_left_over(touched_at: i64, days: u32, now: i64) -> bool {
    days > 0 && now.saturating_sub(touched_at) >= i64::from(days) * 24 * 60 * 60 * 1000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_is_left_over_once_nobody_touched_it_for_its_days() {
        let day = 24 * 60 * 60 * 1000;
        assert!(!is_left_over(5 * day, 30, 35 * day - 1));
        assert!(is_left_over(5 * day, 30, 35 * day));
        assert!(!is_left_over(5 * day, 0, 500 * day));
        // The clock was put back.
        assert!(!is_left_over(5 * day, 30, 0));
    }
}
