use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;

use solar_domain::{Entropy, SolarResult};

pub use solar_guard::Actor;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SessionScope {
    Read,
    Write,
    Exec,
    Consent,
    Admin,
}

#[derive(Debug, Clone)]
pub struct Session {
    pub scopes: BTreeSet<SessionScope>,
    pub actor: Actor,
}

impl Session {
    #[must_use]
    pub fn owner() -> Self {
        Self {
            scopes: [
                SessionScope::Read,
                SessionScope::Write,
                SessionScope::Exec,
                SessionScope::Consent,
                SessionScope::Admin,
            ]
            .into_iter()
            .collect(),
            actor: Actor::User,
        }
    }

    #[must_use]
    pub fn external(scopes: &[SessionScope]) -> Self {
        Self {
            scopes: scopes
                .iter()
                .copied()
                .filter(|s| !matches!(s, SessionScope::Consent | SessionScope::Admin))
                .collect(),
            actor: Actor::External,
        }
    }
}

#[derive(Debug, Default)]
pub struct Sessions {
    by_token: HashMap<[u8; 32], Session>,
}

impl Sessions {
    pub fn issue(&mut self, entropy: &dyn Entropy, session: Session) -> SolarResult<String> {
        let mut raw = [0u8; 32];
        entropy.fill(&mut raw)?;
        let token = raw.iter().fold(String::new(), |mut acc, b| {
            let _ = write!(acc, "{b:02x}");
            acc
        });
        self.by_token
            .insert(*blake3::hash(token.as_bytes()).as_bytes(), session);
        Ok(token)
    }

    #[must_use]
    pub fn lookup(&self, token: &str) -> Option<Session> {
        self.by_token
            .get(blake3::hash(token.as_bytes()).as_bytes())
            .cloned()
    }

    pub fn revoke(&mut self, token: &str) -> bool {
        self.by_token
            .remove(blake3::hash(token.as_bytes()).as_bytes())
            .is_some()
    }
}
