use crate::{Holder, JobId};
use std::fmt;

/// A ticket's number within its worksite, as people say it: `#12`. Numbers count per worksite and not per server, so a
/// worksite can move to another store without renumbering. Every link between tickets stays inside one worksite for the
/// same reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(transparent)
)]
pub struct TicketNumber(pub u32);

impl fmt::Display for TicketNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// Defines a closed set of words with one spelling, shared by the wire, the database and the messages.
macro_rules! words {
    ($(#[$doc:meta])* $name:ident { $($(#[$vdoc:meta])* $variant:ident = $word:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[cfg_attr(
            feature = "serde",
            derive(serde::Serialize, serde::Deserialize),
            serde(rename_all = "snake_case")
        )]
        pub enum $name { $($(#[$vdoc])* $variant),+ }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $word),+ }
            }

            pub fn parse(raw: &str) -> Option<Self> {
                match raw { $($word => Some(Self::$variant),)+ _ => None }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}
pub(crate) use words;

words!(
    /// The column a ticket sits in on the board.
    TicketState {
        /// Filed, and not yet decided on.
        New = "new",
        /// In its worksite's queue, for anyone there to claim.
        Ready = "ready",
        /// Being worked on by its holder.
        Claimed = "claimed",
        /// Held, and waiting for something the holder named.
        Blocked = "blocked",
        /// Reported finished, waiting for a foreman or the person to look.
        Done = "done",
        Closed = "closed",
    }
);

words!(CloseReason {
    Merged = "merged",
    Completed = "completed",
    Dropped = "dropped",
});

words!(
    /// What an entry in a ticket's history records.
    UpdateKind {
        Filed = "filed",
        /// New to ready.
        Promote = "promote",
        /// Moved within the queue.
        Rerank = "rerank",
        /// Claimed, or picked up again by its holder after being blocked.
        Claim = "claim",
        /// Claimed from another holder, by the job it was assigned to.
        Takeover = "takeover",
        Block = "block",
        Done = "done",
        /// Let go by its holder.
        Release = "release",
        /// Let go by Hopper because the holder's session ended.
        ReleaseSessionEnd = "release_session_end",
        /// Done back to ready.
        Return = "return",
        Close = "close",
    }
);

words!(LinkKind {
    Branch = "branch",
    Pull = "pull",
});

/// Who holds a ticket and since when, in milliseconds since the epoch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hold {
    pub holder: Holder,
    pub since: i64,
}

/// A ticket's state with exactly the facts that state has. A holder without a claim, or a close reason on an open
/// ticket, cannot be written down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    New,
    Ready,
    Claimed(Hold),
    Blocked(Hold),
    Done,
    Closed(CloseReason),
}

impl Standing {
    pub fn state(&self) -> TicketState {
        match self {
            Self::New => TicketState::New,
            Self::Ready => TicketState::Ready,
            Self::Claimed(_) => TicketState::Claimed,
            Self::Blocked(_) => TicketState::Blocked,
            Self::Done => TicketState::Done,
            Self::Closed(_) => TicketState::Closed,
        }
    }

    pub fn hold(&self) -> Option<&Hold> {
        match self {
            Self::Claimed(hold) | Self::Blocked(hold) => Some(hold),
            Self::New | Self::Ready | Self::Done | Self::Closed(_) => None,
        }
    }
}

/// A job this ticket is meant for. `serial` counts the ticket's assignments and names this one, so that undoing it
/// can never undo a later one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    pub job: JobId,
    pub serial: u32,
}

/// The facts about one ticket that the rules read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    pub number: TicketNumber,
    pub standing: Standing,
    pub assignment: Option<Assignment>,
    /// How many assignments the ticket has ever had.
    pub assignments_made: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_reads_back_as_itself() {
        for state in TicketState::ALL {
            assert_eq!(TicketState::parse(state.as_str()), Some(*state));
        }
        for kind in UpdateKind::ALL {
            assert_eq!(UpdateKind::parse(kind.as_str()), Some(*kind));
        }
        for reason in CloseReason::ALL {
            assert_eq!(CloseReason::parse(reason.as_str()), Some(*reason));
        }
        for kind in LinkKind::ALL {
            assert_eq!(LinkKind::parse(kind.as_str()), Some(*kind));
        }
        assert_eq!(TicketState::parse("Ready"), None);
        assert_eq!(UpdateKind::parse("note"), None);
    }
}
