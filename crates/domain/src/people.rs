use crate::{AgentId, BoatId, DockId, PlaceKey};

/// Who is asking, as the server worked it out from their credential. Never built from anything the request says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Caller {
    /// The person Boathouse works for.
    Human,
    /// Runs one dock and sends its boats out.
    Dockmaster { agent: AgentId, dock: DockId },
    /// The agent in one open boat, held to its dock's place.
    Skipper {
        agent: AgentId,
        boat: BoatId,
        dock: DockId,
        place: PlaceKey,
    },
}

impl Caller {
    pub fn dock(&self) -> Option<&DockId> {
        match self {
            Self::Human => None,
            Self::Dockmaster { dock, .. } | Self::Skipper { dock, .. } => Some(dock),
        }
    }

    pub fn boat(&self) -> Option<&BoatId> {
        match self {
            Self::Skipper { boat, .. } => Some(boat),
            Self::Human | Self::Dockmaster { .. } => None,
        }
    }

    /// The person and the dockmasters decide what is worked on. Skippers do the work.
    pub fn runs_the_board(&self) -> bool {
        !matches!(self, Self::Skipper { .. })
    }

    /// A skipper acts only in its dock's place. A dockmaster may reach other places on purpose, to file or tidy there.
    pub fn may_act_in(&self, place: &PlaceKey) -> bool {
        match self {
            Self::Human | Self::Dockmaster { .. } => true,
            Self::Skipper { place: own, .. } => own == place,
        }
    }

    /// The holder this caller becomes by claiming a ticket.
    pub fn as_holder(&self) -> Holder {
        match self {
            Self::Human => Holder::Human,
            Self::Dockmaster { agent, dock } => Holder::Dockmaster {
                agent: agent.clone(),
                dock: dock.clone(),
            },
            Self::Skipper {
                agent, boat, dock, ..
            } => Holder::Skipper {
                agent: agent.clone(),
                boat: boat.clone(),
                dock: dock.clone(),
            },
        }
    }

    pub fn as_actor(&self) -> Actor {
        match self {
            Self::Human => Actor::Human,
            Self::Dockmaster { agent, .. } | Self::Skipper { agent, .. } => {
                Actor::Agent(agent.clone())
            }
        }
    }
}

/// Who holds a ticket. A boat keeps its hold when its skipper restarts, so a skipper is matched by boat and never by
/// session or terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holder {
    Human,
    Dockmaster {
        agent: AgentId,
        dock: DockId,
    },
    Skipper {
        agent: AgentId,
        boat: BoatId,
        dock: DockId,
    },
}

impl Holder {
    pub fn is(&self, caller: &Caller) -> bool {
        match (self, caller) {
            (Self::Human, Caller::Human) => true,
            (Self::Dockmaster { agent, .. }, Caller::Dockmaster { agent: who, .. }) => agent == who,
            (Self::Skipper { boat, .. }, Caller::Skipper { boat: who, .. }) => boat == who,
            _ => false,
        }
    }

    pub fn dock(&self) -> Option<&DockId> {
        match self {
            Self::Human => None,
            Self::Dockmaster { dock, .. } | Self::Skipper { dock, .. } => Some(dock),
        }
    }

    pub fn boat(&self) -> Option<&BoatId> {
        match self {
            Self::Skipper { boat, .. } => Some(boat),
            Self::Human | Self::Dockmaster { .. } => None,
        }
    }

    /// How a refusal names the holder. Ids only: a boat's name is text an agent chose.
    pub(crate) fn describe(&self) -> String {
        match self {
            Self::Human => "the person".to_owned(),
            Self::Dockmaster { dock, .. } => format!("the dockmaster of {dock}"),
            Self::Skipper { boat, .. } => format!("boat {boat}"),
        }
    }
}

/// Who wrote a ticket, an update or a link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Actor {
    Human,
    /// Boathouse itself, for example when a session ends and its tickets go back to the queue.
    Program,
    Agent(AgentId),
}
