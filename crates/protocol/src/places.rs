use boathouse_domain::PlaceKey;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub key: PlaceKey,
    /// What to call it on screen. The folder's own name unless the person chose another.
    pub label: String,
    pub added_at: i64,
    /// Tickets that are not closed.
    pub open_tickets: u32,
    /// Posts the person has not read, in all its conversations that are not archived.
    pub unread: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacesResponse {
    pub places: Vec<Place>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddPlace {
    pub key: PlaceKey,
    #[serde(default)]
    pub label: Option<String>,
}
