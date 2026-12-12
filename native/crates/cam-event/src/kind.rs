use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Motion,
    Person,
    Face,
    Vehicle,
    Plate,
    Animal,
    Package,
    Object,
    Sound,
    Line,
    Zone,
    Tamper,
    Offline,
    Online,
    Caption,
    Fall,
    Cry,
    Covered,
    Visitor,
    Parked,
}

impl Kind {
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Motion => "motion",
            Self::Person => "person",
            Self::Face => "face",
            Self::Vehicle => "vehicle",
            Self::Plate => "plate",
            Self::Animal => "animal",
            Self::Package => "package",
            Self::Object => "object",
            Self::Sound => "sound",
            Self::Line => "line",
            Self::Zone => "zone",
            Self::Tamper => "tamper",
            Self::Offline => "offline",
            Self::Online => "online",
            Self::Caption => "caption",
            Self::Fall => "fall",
            Self::Cry => "cry",
            Self::Covered => "covered",
            Self::Visitor => "visitor",
            Self::Parked => "parked",
        }
    }
}
