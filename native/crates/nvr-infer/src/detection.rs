use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const SCALE: u16 = 1000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Detection {
    pub class: String,
    pub score_permille: u16,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

impl Detection {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.w > 0
            && self.h > 0
            && self.score_permille <= SCALE
            && u32::from(self.x).saturating_add(u32::from(self.w)) <= u32::from(SCALE)
            && u32::from(self.y).saturating_add(u32::from(self.h)) <= u32::from(SCALE)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    pub width: u16,
    pub height: u16,
    pub data: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thresholds {
    pub default_permille: u16,
    pub per_class: BTreeMap<String, u16>,
}

impl Thresholds {
    #[must_use]
    pub fn passes(&self, d: &Detection) -> bool {
        let limit = self
            .per_class
            .get(&d.class)
            .copied()
            .unwrap_or(self.default_permille);
        d.score_permille >= limit
    }
}
