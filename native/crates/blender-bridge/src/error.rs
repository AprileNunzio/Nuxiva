use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeError {
    Invalid(&'static str),
    Budget,
    Malformed,
}

pub type BridgeResult<T> = Result<T, BridgeError>;

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(what) => write!(f, "blender.error.invalid.{what}"),
            Self::Budget => f.write_str("blender.error.budget"),
            Self::Malformed => f.write_str("blender.error.malformed"),
        }
    }
}

impl std::error::Error for BridgeError {}
