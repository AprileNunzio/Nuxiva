use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgendaError {
    Invalid(&'static str),
    Budget,
    Malformed,
}

pub type AgendaResult<T> = Result<T, AgendaError>;

impl fmt::Display for AgendaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(what) => write!(f, "agenda.error.invalid.{what}"),
            Self::Budget => f.write_str("agenda.error.budget"),
            Self::Malformed => f.write_str("agenda.error.malformed"),
        }
    }
}

impl std::error::Error for AgendaError {}
