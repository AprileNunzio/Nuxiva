use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionPreference {
    Full,
    Reduced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Motion {
    pub fast_ms: u32,
    pub base_ms: u32,
    pub slow_ms: u32,
    pub parallax: bool,
}

impl Motion {
    #[must_use]
    pub const fn for_preference(preference: MotionPreference) -> Self {
        match preference {
            MotionPreference::Full => Self {
                fast_ms: 120,
                base_ms: 220,
                slow_ms: 420,
                parallax: true,
            },
            MotionPreference::Reduced => Self {
                fast_ms: 0,
                base_ms: 0,
                slow_ms: 0,
                parallax: false,
            },
        }
    }
}
