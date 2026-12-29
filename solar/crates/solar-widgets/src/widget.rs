use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Clock,
    System,
    Nodes,
    Memory,
    Events,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Placement {
    pub col: u8,
    pub row: u8,
    pub width: u8,
    pub height: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Widget {
    pub id: String,
    pub title_key: String,
    pub kind: Kind,
    pub placement: Placement,
    pub visible_ms: u64,
    pub hidden_ms: u64,
    pub offset_ms: u64,
}

impl Widget {
    #[must_use]
    pub const fn always_visible(&self) -> bool {
        self.hidden_ms == 0
    }

    #[must_use]
    pub const fn cycle_ms(&self) -> u64 {
        self.visible_ms.saturating_add(self.hidden_ms)
    }
}
