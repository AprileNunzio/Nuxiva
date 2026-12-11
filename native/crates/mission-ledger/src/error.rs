use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MissionError {
    Invalid(&'static str),
    State(&'static str),
    Budget,
    Malformed,
}

pub type MissionResult<T> = Result<T, MissionError>;

impl fmt::Display for MissionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(what) => write!(f, "mission.error.invalid.{what}"),
            Self::State(what) => write!(f, "mission.error.state.{what}"),
            Self::Budget => f.write_str("mission.error.budget"),
            Self::Malformed => f.write_str("mission.error.malformed"),
        }
    }
}

impl std::error::Error for MissionError {}
