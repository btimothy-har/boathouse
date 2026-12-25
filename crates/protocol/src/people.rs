use hopper_domain::{AgentId, FloorId, JobId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobRef {
    pub id: JobId,
    pub name: String,
}

/// Who holds or wrote something, as fields. Airport packed this into text such as `floor/job@terminal`, which every
/// reader had to take apart, and which changed whenever an agent moved to another terminal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Person {
    Human,
    /// Hopper itself.
    Program,
    Foreman {
        agent_id: AgentId,
        floor_id: FloorId,
    },
    Operator {
        agent_id: AgentId,
        floor_id: FloorId,
        job: JobRef,
    },
}
