use boathouse_domain::tickets::{TicketNumber, TicketState};
use boathouse_domain::{AgentId, BoatId, PlaceKey};
use serde::{Deserialize, Serialize};

/// Something that changed. It names what to read again and carries no text that anyone wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    /// Grows by one or more with every change. A client that reconnects sends the last one it saw.
    pub id: i64,
    pub at: i64,
    pub place: PlaceKey,
    #[serde(flatten)]
    pub body: ChangeBody,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChangeBody {
    TicketFiled {
        number: TicketNumber,
    },
    TicketMoved {
        number: TicketNumber,
        state: TicketState,
    },
    /// Its title, text, parent, waits or labels changed.
    TicketEdited {
        number: TicketNumber,
    },
    TicketAssigned {
        number: TicketNumber,
        /// Absent when the assignment was withdrawn.
        boat_id: Option<BoatId>,
    },
    ScratchpadChanged {
        entry: i64,
    },
    PlaceAdded,
    /// Somebody posted, or a ticket's change was recorded in its conversation.
    Posted {
        conversation_id: i64,
        post_id: i64,
        /// Present in a ticket's conversation.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ticket: Option<TicketNumber>,
    },
    /// A channel was opened, archived or brought back.
    ChannelChanged {
        conversation_id: i64,
    },
    /// The person read a conversation, perhaps on another screen.
    Read {
        conversation_id: i64,
    },
    /// An agent took a post or answered it.
    Receipt {
        conversation_id: i64,
        post_id: i64,
    },
    /// An agent was opened or closed, or is in another state.
    AgentChanged {
        agent_id: AgentId,
    },
    /// A float plan was filed, or anything about it is different.
    PlanChanged {
        plan_id: i64,
    },
}

/// Where the live feed stands. Sent first on every connection, and whenever the client has to read everything again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedPosition {
    pub cursor: i64,
}
