use hopper_domain::WorksiteKey;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Worksite {
    pub key: WorksiteKey,
    /// What to call it on screen. The folder's own name unless the person chose another.
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorksitesResponse {
    pub worksites: Vec<Worksite>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddWorksite {
    pub key: WorksiteKey,
    #[serde(default)]
    pub label: Option<String>,
}
