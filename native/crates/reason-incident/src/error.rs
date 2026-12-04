use std::fmt;

#[derive(Debug)]
pub enum IncidentError {
    Invalid(&'static str),
    Full,
    Unknown,
    Json(serde_json::Error),
}

pub type IncidentResult<T> = Result<T, IncidentError>;

impl fmt::Display for IncidentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(what) => write!(f, "incident.invalid.{what}"),
            Self::Full => f.write_str("incident.full"),
            Self::Unknown => f.write_str("incident.unknown"),
            Self::Json(_) => f.write_str("incident.json"),
        }
    }
}

impl std::error::Error for IncidentError {}

impl From<serde_json::Error> for IncidentError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}
