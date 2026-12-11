use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkError {
    Invalid(&'static str),
    Denied(&'static str),
    Unsupported(&'static str),
    Missing(&'static str),
    Malformed,
    Budget,
    Io,
    Timeout,
    Failed(i32),
}

pub type LinkResult<T> = Result<T, LinkError>;

impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(what) => write!(f, "app.error.invalid.{what}"),
            Self::Denied(what) => write!(f, "app.error.denied.{what}"),
            Self::Unsupported(what) => write!(f, "app.error.unsupported.{what}"),
            Self::Missing(what) => write!(f, "app.error.missing.{what}"),
            Self::Malformed => f.write_str("app.error.malformed"),
            Self::Budget => f.write_str("app.error.budget"),
            Self::Io => f.write_str("app.error.io"),
            Self::Timeout => f.write_str("app.error.timeout"),
            Self::Failed(code) => write!(f, "app.error.failed.{code}"),
        }
    }
}

impl std::error::Error for LinkError {}

impl From<blender_bridge::BridgeError> for LinkError {
    fn from(error: blender_bridge::BridgeError) -> Self {
        match error {
            blender_bridge::BridgeError::Invalid(what) => Self::Invalid(what),
            blender_bridge::BridgeError::Budget => Self::Budget,
            blender_bridge::BridgeError::Malformed => Self::Malformed,
        }
    }
}

pub(crate) fn check(ok: bool, what: &'static str) -> LinkResult<()> {
    if ok {
        Ok(())
    } else {
        Err(LinkError::Invalid(what))
    }
}
