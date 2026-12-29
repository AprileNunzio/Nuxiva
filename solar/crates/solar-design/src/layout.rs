use serde::Serialize;

pub const COMPACT_MAX_WIDTH: u32 = 719;
pub const MIN_TOUCH_TARGET: u32 = 44;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Breakpoint {
    Compact,
    Medium,
    Expanded,
    Wide,
}

#[must_use]
pub const fn breakpoint_for(width: u32) -> Breakpoint {
    match width {
        0..=COMPACT_MAX_WIDTH => Breakpoint::Compact,
        720..=1279 => Breakpoint::Medium,
        1280..=1919 => Breakpoint::Expanded,
        _ => Breakpoint::Wide,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Spacing {
    pub xs: u32,
    pub sm: u32,
    pub md: u32,
    pub lg: u32,
    pub xl: u32,
    pub radius: u32,
}

impl Spacing {
    #[must_use]
    pub const fn standard() -> Self {
        Self {
            xs: 4,
            sm: 8,
            md: 16,
            lg: 24,
            xl: 40,
            radius: 14,
        }
    }
}
