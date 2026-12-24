use boathouse_domain::{AgentId, BoatId, DockId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoatRef {
    pub id: BoatId,
    pub name: String,
}

/// Who holds or wrote something, as fields. Airport packed this into text such as `dock/boat@terminal`, which every
/// reader had to take apart, and which changed whenever an agent moved to another terminal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Person {
    Human,
    /// Boathouse itself.
    Program,
    Dockmaster {
        agent_id: AgentId,
        dock_id: DockId,
    },
    Skipper {
        agent_id: AgentId,
        dock_id: DockId,
        boat: BoatRef,
    },
}
