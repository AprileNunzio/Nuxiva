use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventError {
    Camera,
    Label,
    Confidence,
    Timestamp,
    Zone,
    BBox,
    Room,
    Text,
}

impl EventError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Camera => "event.camera.invalid",
            Self::Label => "event.label.invalid",
            Self::Confidence => "event.confidence.invalid",
            Self::Timestamp => "event.timestamp.invalid",
            Self::Zone => "event.zone.invalid",
            Self::BBox => "event.bbox.invalid",
            Self::Room => "event.room.invalid",
            Self::Text => "event.text.invalid",
        }
    }
}

impl fmt::Display for EventError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for EventError {}
