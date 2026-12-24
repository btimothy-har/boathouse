use boathouse_domain::DockId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Shown as `S12`. Numbers are never used again.
    pub id: i64,
    /// The dock that wrote it. Later docks at the same place read it too.
    pub dock_id: DockId,
    pub text: String,
    /// Left out of a search's answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    pub standing_rule: bool,
    pub at: i64,
    pub struck_at: Option<i64>,
    pub struck_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntriesResponse {
    pub entries: Vec<Entry>,
    /// How many more matched than the limit allowed.
    pub more: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WriteEntry {
    pub text: String,
    #[serde(default)]
    pub evidence: Option<String>,
    #[serde(default)]
    pub standing_rule: bool,
    /// As in `FileTicket`.
    #[serde(default)]
    pub key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StrikeEntry {
    pub reason: String,
}
