use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteError {
    Invalid(&'static str),
    Unknown,
    Expired,
    Revoked,
    Exhausted,
    HostMismatch,
    Full,
    Seal,
    Tampered,
}

impl RemoteError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Invalid(what) => what,
            Self::Unknown => "remote.unknown",
            Self::Expired => "remote.expired",
            Self::Revoked => "remote.revoked",
            Self::Exhausted => "remote.exhausted",
            Self::HostMismatch => "remote.host_mismatch",
            Self::Full => "remote.full",
            Self::Seal => "remote.seal",
            Self::Tampered => "remote.tampered",
        }
    }
}

impl fmt::Display for RemoteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for RemoteError {}

pub type RemoteResult<T> = Result<T, RemoteError>;
