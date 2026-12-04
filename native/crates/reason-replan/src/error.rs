use std::fmt;

#[derive(Debug)]
pub enum ReplanError {
    Invalid(&'static str),
    Json(serde_json::Error),
}

pub type ReplanResult<T> = Result<T, ReplanError>;

impl fmt::Display for ReplanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(what) => write!(f, "replan.invalid.{what}"),
            Self::Json(_) => f.write_str("replan.json"),
        }
    }
}

impl std::error::Error for ReplanError {}

impl From<serde_json::Error> for ReplanError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}
