use std::fmt;

#[derive(Debug)]
pub enum EpisodeError {
    Invalid(&'static str),
    Full,
    Capped,
    Unknown,
    Json(serde_json::Error),
}

pub type EpisodeResult<T> = Result<T, EpisodeError>;

impl fmt::Display for EpisodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(what) => write!(f, "episode.invalid.{what}"),
            Self::Full => f.write_str("episode.full"),
            Self::Capped => f.write_str("episode.capped"),
            Self::Unknown => f.write_str("episode.unknown"),
            Self::Json(_) => f.write_str("episode.json"),
        }
    }
}

impl std::error::Error for EpisodeError {}

impl From<serde_json::Error> for EpisodeError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}
