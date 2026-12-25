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

/// Whether an agent waits for the person, or a skipper for its dockmaster. One that is at rest does while it holds
/// tickets, since a turn's end is not the work's. It does not when it waits for something that is shown by itself or
/// comes by itself: an answer to what it asked, or to a held plan, or the result of a check.
pub fn waits_for_person(standing: Standing, holds_tickets: bool, waits_elsewhere: bool) -> bool {
    match standing {
        Standing::Busy => false,
        Standing::AtRest => holds_tickets && !waits_elsewhere,
        Standing::Stuck => true,
    }
}

/// How a boat is, in the words of whatever holds the terminals. Boathouse concludes nothing from the time that passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Working,
    /// Its turn is over, which does not say that its work is.
    Idle,
    /// Something waits for an answer at its terminal.
    Blocked,
    /// Its turn failed.
    Error,
    /// Its working copy is being made, or its engine has not called yet.
    Starting,
    /// Its program does not run any more, and the boat is still open.
    Ended,
    /// Nobody can tell right now.
    Unseen,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::Idle => "idle",
            Self::Blocked => "blocked",
            Self::Error => "error",
            Self::Starting => "starting",
            Self::Ended => "ended",
            Self::Unseen => "cannot be seen",
        }
    }
}

/// How many boats are how: "Boats: 2 working, 1 idle, 1 ended". `None` without a boat.
pub fn boats_line(mut boats: Vec<Status>) -> Option<String> {
    boats.sort_unstable();
    let counts: Vec<String> = boats
        .chunk_by(|a, b| a == b)
        .map(|same| format!("{} {}", same.len(), same[0].as_str()))
        .collect();
    (!counts.is_empty()).then(|| format!("Boats: {}", counts.join(", ")))
}

/// What keeps a skipper from going on, so that its dockmaster has to hear of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trouble {
    /// Its program does not run any more.
    Ended,
    /// Its turn failed.
    Failed,
    /// Something waits for an answer at its terminal.
    Waits,
    /// Its turn is over and its work is not.
    Idle,
}

impl Trouble {
    pub const ALL: [Self; 4] = [Self::Ended, Self::Failed, Self::Waits, Self::Idle];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ended => "boat_ended",
            Self::Failed => "boat_failed",
            Self::Waits => "boat_waits",
            Self::Idle => "boat_idle",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.as_str() == raw)
    }

    /// What a dockmaster is told. `line` is why it ended, or what its terminal says.
    pub fn told(self, boat: &str, line: &str) -> String {
        let shown = match line {
            "" => String::new(),
            line => format!(": \"{line}\""),
        };
        match self {
            Self::Ended => format!(
                "The skipper of {boat} does not run any more. {line}. Ask the person before you start it again with \
                 restart_boat."
            ),
            Self::Failed => format!(
                "The last turn of the skipper of {boat} failed{shown}. See read_screen. It goes on when you write to \
                 it in its ticket."
            ),
            Self::Waits => format!(
                "Something at the terminal of the skipper of {boat} waits for an answer{shown}. It takes no posts \
                 until somebody answers there, so tell the person. See read_screen."
            ),
            Self::Idle => format!(
                "The skipper of {boat} has ended its turn, and its ticket is neither finished nor blocked. Read the \
                 ticket, and tell it there what to do next."
            ),
        }
    }
}

/// How long something has to last before a dockmaster hears of it. Most of it passes by itself: the next post starts a
/// turn, and whoever sits at the terminal answers there.
pub const TROUBLE_LASTS_MS: i64 = 30_000;

/// Whether something that began at `since` has lasted long enough. Without a time it is old.
pub fn has_lasted(since: Option<i64>, now: i64) -> bool {
    since.is_none_or(|since| now - since >= TROUBLE_LASTS_MS)
}

/// How often the checkout of a dockmaster at rest is brought up to date.
pub const LOOK_EVERY_MS: i64 = 300_000;

/// The last time that somebody looked whether a checkout is up to date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Looked {
    pub at: i64,
    /// Since when its dockmaster had been at rest.
    pub rests_since: Option<i64>,
}

/// Whether to look again: after every turn, since that may have merged something, and now and then.
pub fn look_due(last: Option<Looked>, rests_since: Option<i64>, now: i64) -> bool {
    last.is_none_or(|last| last.rests_since != rests_since || now - last.at >= LOOK_EVERY_MS)
}

/// What a checkout would lose if it followed the default branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsaved {
    Changes,
    Commits,
}

/// Why a dockmaster's checkout does not follow the default branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeftBehind {
    /// How many commits it lacks.
    pub by: u32,
    pub because: Unsaved,
}

impl LeftBehind {
    /// What its dockmaster is told.
    pub fn told(self) -> String {
        let s = if self.by == 1 { "" } else { "s" };
        let has = match self.because {
            Unsaved::Changes => "files that are not committed",
            Unsaved::Commits => "commits that are not on the default branch",
        };
        format!(
            "Your folder is {} commit{s} behind the default branch and stays there, because it has {has}. Save what \
             is worth keeping, and drop the rest. The folder is brought up to date after that turn.",
            self.by
        )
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
    short(&format!("{kind}-{}", plain_words(what)))
}

/// What a person's view of a boat is called, where it is listed below its dockmaster: the boat's name.
pub fn view_name(boat: &str) -> String {
    let name = plain_words(boat);
    // A `t` and a number is an address of a terminal, and no name may look like one.
    let after = name.strip_prefix('t').and_then(|rest| rest.chars().next());
    if name.is_empty() || after.is_some_and(|c| c.is_ascii_digit()) {
        return short(&format!("boat-{name}"));
    }
    short(&name)
}

fn plain_words(text: &str) -> String {
    let words = text.split(|c: char| !c.is_ascii_alphanumeric());
    let words: Vec<String> = words
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    words.join("-")
}

fn short(name: &str) -> String {
    let end = name.len().min(LONGEST_NAME);
    name[..end].trim_end_matches('-').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentId, BoatId, RefusalKind};

    #[test]
    fn boats_are_counted_by_how_they_are() {
        use Status::{Blocked, Ended, Idle, Unseen, Working};
        assert_eq!(boats_line(vec![]), None);
        assert_eq!(
            boats_line(vec![Ended, Working, Idle, Blocked, Working]).as_deref(),
            Some("Boats: 2 working, 1 idle, 1 blocked, 1 ended")
        );
        assert_eq!(
            boats_line(vec![Unseen, Unseen]).as_deref(),
            Some("Boats: 2 cannot be seen")
        );
    }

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
    fn a_view_is_called_after_its_boat() {
        for (boat, name) in [
            ("swift", "swift"),
            ("Fix the log-in", "fix-the-log-in"),
            ("t7", "boat-t7"),
            ("tern", "tern"),
            ("船", "boat"),
        ] {
            assert_eq!(view_name(boat), name);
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
    fn trouble_is_told_once_it_lasts() {
        assert!(has_lasted(None, 0) && has_lasted(Some(1), TROUBLE_LASTS_MS + 1));
        assert!(!has_lasted(Some(2), TROUBLE_LASTS_MS + 1));
        for trouble in Trouble::ALL {
            assert_eq!(Trouble::parse(trouble.as_str()), Some(trouble));
            assert!(trouble.told("swift", "why").contains("swift"));
        }
        let ended = Trouble::Ended.told("swift", "Its program ended by itself");
        assert!(
            ended.contains("by itself. Ask the person before"),
            "{ended}"
        );
    }

    #[test]
    fn a_checkout_is_looked_at_after_each_turn_and_now_and_then() {
        let last = Some(Looked {
            at: 10,
            rests_since: Some(5),
        });
        assert!(look_due(None, Some(5), 10));
        assert!(!look_due(last, Some(5), 9 + LOOK_EVERY_MS));
        assert!(look_due(last, Some(5), 10 + LOOK_EVERY_MS));
        assert!(look_due(last, Some(11), 12));
        let left = LeftBehind {
            by: 1,
            because: Unsaved::Changes,
        };
        assert!(left.told().contains("is 1 commit behind"));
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
