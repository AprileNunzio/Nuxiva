use std::fmt;

#[derive(Debug)]
pub enum LearnError {
    Invalid(&'static str),
    Rejected { path: String, finding: &'static str },
    Store,
    Drift(String),
    Json(serde_json::Error),
}

pub type LearnResult<T> = Result<T, LearnError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreError;

impl fmt::Display for LearnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(what) => write!(f, "learn.invalid.{what}"),
            Self::Rejected { finding, .. } => write!(f, "learn.rejected.{finding}"),
            Self::Store => f.write_str("learn.store"),
            Self::Drift(_) => f.write_str("learn.drift"),
            Self::Json(_) => f.write_str("learn.json"),
        }
    }
}

impl std::error::Error for LearnError {}

impl From<serde_json::Error> for LearnError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}

impl From<StoreError> for LearnError {
    fn from(_: StoreError) -> Self {
        Self::Store
    }
}
