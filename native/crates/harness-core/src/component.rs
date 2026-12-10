use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Component {
    SystemPrompt,
    Guardrails,
    Memory,
    ToolGuidance,
    Subagents,
    Skills,
    Scripts,
    Plugins,
}

impl Component {
    pub const ALL: [Self; 8] = [
        Self::SystemPrompt,
        Self::Guardrails,
        Self::Memory,
        Self::ToolGuidance,
        Self::Subagents,
        Self::Skills,
        Self::Scripts,
        Self::Plugins,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SystemPrompt => "system_prompt",
            Self::Guardrails => "guardrails",
            Self::Memory => "memory",
            Self::ToolGuidance => "tool_guidance",
            Self::Subagents => "subagents",
            Self::Skills => "skills",
            Self::Scripts => "scripts",
            Self::Plugins => "plugins",
        }
    }

    #[must_use]
    pub const fn executable(self) -> bool {
        matches!(self, Self::Scripts | Self::Plugins)
    }

    #[must_use]
    pub const fn default_locked(self) -> bool {
        matches!(self, Self::Guardrails | Self::Scripts | Self::Plugins)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    locked: [bool; 8],
}

impl Policy {
    #[must_use]
    pub fn strict() -> Self {
        let mut locked = [false; 8];
        for (slot, component) in locked.iter_mut().zip(Component::ALL) {
            *slot = component.default_locked();
        }
        Self { locked }
    }

    #[must_use]
    pub fn with_lock(mut self, component: Component, locked: bool) -> Self {
        if let Some(slot) = Component::ALL
            .iter()
            .position(|c| *c == component)
            .and_then(|index| self.locked.get_mut(index))
        {
            *slot = locked;
        }
        self
    }

    #[must_use]
    pub fn is_locked(&self, component: Component) -> bool {
        Component::ALL
            .iter()
            .position(|c| *c == component)
            .and_then(|index| self.locked.get(index))
            .copied()
            .unwrap_or(true)
    }
}

impl Default for Policy {
    fn default() -> Self {
        Self::strict()
    }
}
