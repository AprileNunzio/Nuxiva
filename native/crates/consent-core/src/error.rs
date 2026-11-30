use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsentError {
    Invalid(&'static str),
    Unknown,
    Expired,
    Mismatch,
    Decided,
    Full,
    Tampered,
    Random,
}

impl fmt::Display for ConsentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(what) => write!(f, "consent.invalid.{what}"),
            Self::Unknown => f.write_str("consent.unknown"),
            Self::Expired => f.write_str("consent.expired"),
            Self::Mismatch => f.write_str("consent.mismatch"),
            Self::Decided => f.write_str("consent.decided"),
            Self::Full => f.write_str("consent.full"),
            Self::Tampered => f.write_str("consent.tampered"),
            Self::Random => f.write_str("consent.random"),
        }
    }
}

impl std::error::Error for ConsentError {}

pub type ConsentResult<T> = Result<T, ConsentError>;
