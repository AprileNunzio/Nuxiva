use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TutorError {
    Invalid(&'static str),
    Budget,
    Malformed,
    UnknownCard,
}

pub type TutorResult<T> = Result<T, TutorError>;

impl fmt::Display for TutorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(what) => write!(f, "tutor.error.invalid.{what}"),
            Self::Budget => f.write_str("tutor.error.budget"),
            Self::Malformed => f.write_str("tutor.error.malformed"),
            Self::UnknownCard => f.write_str("tutor.error.unknown_card"),
        }
    }
}

impl std::error::Error for TutorError {}
