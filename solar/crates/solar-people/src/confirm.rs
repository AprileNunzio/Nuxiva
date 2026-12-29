#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Confirm {
    Free,
    Announce,
    Voice,
    TrustedDevice,
    SecondFactor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Evidence {
    VoiceReply,
    TrustedPhone,
    PhysicalPresence,
    Passkey,
    ChallengePhrase,
}

impl Evidence {
    #[must_use]
    pub const fn level(self) -> Confirm {
        match self {
            Self::VoiceReply => Confirm::Voice,
            Self::TrustedPhone | Self::PhysicalPresence => Confirm::TrustedDevice,
            Self::Passkey | Self::ChallengePhrase => Confirm::SecondFactor,
        }
    }
}

#[must_use]
pub fn satisfied(required: Confirm, evidence: &[Evidence]) -> bool {
    required == Confirm::Free
        || required == Confirm::Announce
        || evidence.iter().any(|e| e.level() >= required)
}

pub const SENSITIVE_ACTIONS: [&str; 7] = [
    "lock.unlock",
    "purchase",
    "delete",
    "send_external",
    "permission.change",
    "security.change",
    "minor_data.access",
];

#[must_use]
pub fn is_sensitive(action: &str) -> bool {
    SENSITIVE_ACTIONS.contains(&action)
}

#[must_use]
pub const fn sensitive_floor() -> Confirm {
    Confirm::TrustedDevice
}
