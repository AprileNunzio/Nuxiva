#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum NodeState {
    Pending,
    Known,
    Online,
    Degraded,
    Offline,
    Quarantined,
    Revoked,
}

impl NodeState {
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Known => "known",
            Self::Online => "online",
            Self::Degraded => "degraded",
            Self::Offline => "offline",
            Self::Quarantined => "quarantined",
            Self::Revoked => "revoked",
        }
    }

    #[must_use]
    pub const fn can_move_to(self, to: Self) -> bool {
        use NodeState::{Degraded, Known, Offline, Online, Pending, Quarantined, Revoked};
        match (self, to) {
            (Revoked, _) => false,
            (_, Revoked)
            | (Pending, Known)
            | (Known | Offline | Degraded, Online)
            | (Online, Degraded | Offline)
            | (Degraded, Offline)
            | (Online | Degraded | Known | Offline | Pending, Quarantined)
            | (Quarantined | Online | Degraded | Known | Offline, Pending) => true,
            _ => false,
        }
    }

    #[must_use]
    pub const fn serves_tasks(self) -> bool {
        matches!(self, Self::Online | Self::Degraded)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateChange {
    pub node: solar_node::NodeId,
    pub from: Option<NodeState>,
    pub to: NodeState,
    pub at_ms: u64,
}
