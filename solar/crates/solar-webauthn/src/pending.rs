use solar_domain::{Entropy, SolarError, SolarResult};

use crate::b64;

const TTL_MS: u64 = 120_000;
const MAX_PENDING: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Register,
    Login,
}

#[derive(Debug)]
struct Entry {
    challenge: String,
    purpose: Purpose,
    subject: String,
    expires_ms: u64,
}

#[derive(Debug, Default)]
pub struct Pending {
    entries: Vec<Entry>,
}

impl Pending {
    pub fn issue(
        &mut self,
        purpose: Purpose,
        subject: &str,
        entropy: &dyn Entropy,
        now_ms: u64,
    ) -> SolarResult<String> {
        self.entries.retain(|e| e.expires_ms > now_ms);
        if self.entries.len() >= MAX_PENDING {
            self.entries.remove(0);
        }
        let mut raw = [0u8; 32];
        entropy.fill(&mut raw)?;
        let challenge = b64::encode(&raw);
        self.entries.push(Entry {
            challenge: challenge.clone(),
            purpose,
            subject: subject.to_owned(),
            expires_ms: now_ms.saturating_add(TTL_MS),
        });
        Ok(challenge)
    }

    pub fn consume(
        &mut self,
        purpose: Purpose,
        challenge: &str,
        now_ms: u64,
    ) -> SolarResult<String> {
        let position = self.entries.iter().position(|e| {
            e.purpose == purpose && e.challenge == challenge && e.expires_ms > now_ms
        });
        match position {
            Some(index) => Ok(self.entries.remove(index).subject),
            None => Err(SolarError::denied("solar.error.webauthn.challenge")),
        }
    }
}
