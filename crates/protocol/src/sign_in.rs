use crate::Person;
use serde::{Deserialize, Serialize};

/// Who the credential sent with a request belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Me {
    pub person: Person,
}

/// A link that signs one browser in, once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkResponse {
    /// Starts with `/`, so the caller puts the address it reaches the server at in front.
    pub path: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerInfo {
    pub version: String,
    /// The number of the newest database change this server knows.
    pub schema: u32,
}
