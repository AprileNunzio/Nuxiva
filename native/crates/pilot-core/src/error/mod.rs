use core::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PilotError {
    InvalidInput(String),
    PolicyDenied(String),
    KillSwitchActive,
    RateLimitExceeded,
    OwnerLockRequired,
    OwnerVerificationFailed,
    CryptoFailure(String),
    SerializationFailure(String),
}

impl fmt::Display for PilotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "invalid_input: {msg}"),
            Self::PolicyDenied(msg) => write!(f, "policy_denied: {msg}"),
            Self::KillSwitchActive => f.write_str("kill_switch_active"),
            Self::RateLimitExceeded => f.write_str("rate_limit_exceeded"),
            Self::OwnerLockRequired => f.write_str("owner_lock_required"),
            Self::OwnerVerificationFailed => f.write_str("owner_verification_failed"),
            Self::CryptoFailure(msg) => write!(f, "crypto_failure: {msg}"),
            Self::SerializationFailure(msg) => write!(f, "serialization_failure: {msg}"),
        }
    }
}

impl std::error::Error for PilotError {}

pub type PilotResult<T> = Result<T, PilotError>;
