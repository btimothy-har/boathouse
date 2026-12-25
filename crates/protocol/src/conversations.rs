use crate::Person;
use boathouse_domain::tickets::{TicketNumber, TicketState, UpdateKind};
use boathouse_domain::{AgentId, PlaceKey};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConversationKind {
    Channel {
        name: String,
        archived_at: Option<i64>,
    },
    Ticket {
        number: TicketNumber,
        title: String,
        state: TicketState,
    },
    /// The person and one agent.
    Direct { agent: Person },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conversation {
    pub id: i64,
    pub place: PlaceKey,
    #[serde(flatten)]
    pub about: ConversationKind,
    /// Posts by others that the person has not read.
    pub unread: u32,
    /// Posts by the person that no agent has answered. In a channel also those that no Dockmaster has had yet.
    pub unanswered: u32,
    /// The newest post the person has read, or 0.
    pub read_through: i64,
    pub last_post_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationsResponse {
    pub conversations: Vec<Conversation>,
}

/// One entry in a conversation. A ticket's changes stand between the posts, in the order they happened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Post {
    pub id: i64,
    pub author: Person,
    pub at: i64,
    /// May be empty when it records a change that needed no words.
    pub text: String,
    /// What this entry did to the ticket. Absent when somebody was only talking.
    pub change: Option<UpdateKind>,
    /// The agents it is for, and how far it got with each.
    pub receipts: Vec<Receipt>,
    /// Set when an agent asks the person something with it.
    pub ask: Option<Ask>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Ask {
    /// It waits for the person.
    Open,
    /// The person answered with the post `by`.
    Answered { by: i64 },
    /// The agent was closed before there was an answer.
    Withdrawn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    pub agent: Person,
    #[serde(flatten)]
    pub progress: Progress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "progress", rename_all = "snake_case")]
pub enum Progress {
    /// It waits for the agent.
    Posted,
    /// It entered a turn of the agent.
    Taken { at: i64 },
    /// The agent answered with the post `by`.
    Answered { at: i64, by: i64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostsResponse {
    pub conversation: Conversation,
    /// Oldest first.
    pub posts: Vec<Post>,
    /// There are posts before the first one here. Ask again with `before` set to its id.
    pub older: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenChannel {
    pub place: PlaceKey,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditChannel {
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WritePost {
    pub text: String,
    /// Chosen by the sender. Posting again with the same key answers with the first post and writes nothing, so a
    /// client that lost the answer can always send again.
    #[serde(default)]
    pub key: Option<String>,
    /// Agents that shall hear of it besides those who do anyway. Each has to be able to read it.
    #[serde(default)]
    pub mentions: Vec<AgentId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkRead {
    pub through: i64,
}
