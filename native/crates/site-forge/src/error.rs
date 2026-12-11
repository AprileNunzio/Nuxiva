use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForgeError {
    Invalid(&'static str),
    Budget,
    Malformed,
    Io(&'static str),
}

pub type ForgeResult<T> = Result<T, ForgeError>;

impl fmt::Display for ForgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(what) => write!(f, "site.error.invalid.{what}"),
            Self::Budget => f.write_str("site.error.budget"),
            Self::Malformed => f.write_str("site.error.malformed"),
            Self::Io(what) => write!(f, "site.error.io.{what}"),
        }
    }
}

impl std::error::Error for ForgeError {}
