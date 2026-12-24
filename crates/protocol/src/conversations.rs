use crate::Person;
use boathouse_domain::PlaceKey;
use boathouse_domain::tickets::{TicketNumber, TicketState, UpdateKind};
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conversation {
    pub id: i64,
    pub place: PlaceKey,
    #[serde(flatten)]
    pub about: ConversationKind,
    /// Posts by others that the person has not read.
    pub unread: u32,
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkRead {
    pub through: i64,
}
