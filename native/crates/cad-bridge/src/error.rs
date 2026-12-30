use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CadError {
    Invalid(&'static str),
    Budget,
    Malformed,
}

pub type CadResult<T> = Result<T, CadError>;

impl fmt::Display for CadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(what) => write!(f, "cad.error.invalid.{what}"),
            Self::Budget => f.write_str("cad.error.budget"),
            Self::Malformed => f.write_str("cad.error.malformed"),
        }
    }
}

impl std::error::Error for CadError {}
