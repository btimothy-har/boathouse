use crate::Person;
use boathouse_domain::PlaceKey;
use boathouse_domain::plans;
use serde::{Deserialize, Serialize};

/// A boat's float plan. A boat has one at a time that is not over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub id: i64,
    pub place: PlaceKey,
    /// Whose plan it is.
    pub skipper: Person,
    #[serde(flatten)]
    pub plan: plans::Plan,
    pub created_at: i64,
    /// When anything about it changed last.
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlansResponse {
    /// Those that are not over first, and the newest first among them.
    pub plans: Vec<Plan>,
}

/// What the person does to a plan. `hold` is the number of the hold that was on the screen, so that an answer never meets
/// a newer one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum ActOnPlan {
    /// Has the skipper go on, or the step checked again after a check without a result.
    Continue {
        hold: u32,
        #[serde(default)]
        text: String,
    },
    /// Lets it pass as it is, or agrees to a change.
    Approve {
        hold: u32,
        #[serde(default)]
        text: String,
    },
    /// Has it fixed after all, or leaves the plan as it was.
    Refuse { hold: u32, text: String },
    /// Ends the plan. What was done stays in the working copy.
    Stop { text: String },
}
