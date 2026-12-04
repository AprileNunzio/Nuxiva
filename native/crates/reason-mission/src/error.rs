use std::fmt;

#[derive(Debug)]
pub enum MissionError {
    Invalid(&'static str),
    TooLarge,
    Json(serde_json::Error),
}

pub type MissionResult<T> = Result<T, MissionError>;

impl fmt::Display for MissionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(what) => write!(f, "mission.invalid.{what}"),
            Self::TooLarge => f.write_str("mission.too_large"),
            Self::Json(_) => f.write_str("mission.json"),
        }
    }
}

impl std::error::Error for MissionError {}

impl From<serde_json::Error> for MissionError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}
