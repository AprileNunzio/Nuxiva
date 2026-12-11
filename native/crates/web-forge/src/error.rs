use std::fmt;

use site_forge::ForgeError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebError {
    Site(ForgeError),
    Invalid(&'static str),
    Malformed,
    Budget,
    Io(&'static str),
}

pub type WebResult<T> = Result<T, WebError>;

impl From<ForgeError> for WebError {
    fn from(error: ForgeError) -> Self {
        Self::Site(error)
    }
}

impl fmt::Display for WebError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Site(error) => error.fmt(f),
            Self::Invalid(what) => write!(f, "webapp.error.invalid.{what}"),
            Self::Malformed => f.write_str("webapp.error.malformed"),
            Self::Budget => f.write_str("webapp.error.budget"),
            Self::Io(what) => write!(f, "webapp.error.io.{what}"),
        }
    }
}

impl std::error::Error for WebError {}
