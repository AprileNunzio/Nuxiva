use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SocialError {
    Invalid(&'static str),
    Budget,
    Malformed,
}

pub type SocialResult<T> = Result<T, SocialError>;

impl fmt::Display for SocialError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(what) => write!(f, "social.error.invalid.{what}"),
            Self::Budget => f.write_str("social.error.budget"),
            Self::Malformed => f.write_str("social.error.malformed"),
        }
    }
}

impl std::error::Error for SocialError {}
