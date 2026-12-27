use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::error::{PilotError, PilotResult};

#[derive(Debug, Clone)]
pub struct OwnerLock {
    enrolled_digest: [u8; 32],
    verified_until_epoch_ms: u64,
    ttl_ms: u64,
}

impl OwnerLock {
    pub fn enroll(voiceprint_bytes: &[u8], ttl_ms: u64) -> PilotResult<Self> {
        if voiceprint_bytes.len() < 16 {
            return Err(PilotError::InvalidInput(String::from(
                "voiceprint_too_short",
            )));
        }
        Ok(Self {
            enrolled_digest: digest_voiceprint(voiceprint_bytes),
            verified_until_epoch_ms: 0,
            ttl_ms: ttl_ms.max(1000),
        })
    }

    pub fn verify(&mut self, candidate_bytes: &[u8], now_epoch_ms: u64) -> PilotResult<()> {
        let candidate_digest = digest_voiceprint(candidate_bytes);
        if !bool::from(self.enrolled_digest.ct_eq(&candidate_digest)) {
            self.verified_until_epoch_ms = 0;
            return Err(PilotError::OwnerVerificationFailed);
        }
        self.verified_until_epoch_ms = now_epoch_ms.saturating_add(self.ttl_ms);
        Ok(())
    }

    #[must_use]
    pub fn is_unlocked(&self, now_epoch_ms: u64) -> bool {
        now_epoch_ms <= self.verified_until_epoch_ms && self.verified_until_epoch_ms > 0
    }

    pub fn lock(&mut self) {
        self.verified_until_epoch_ms = 0;
    }
}

fn digest_voiceprint(bytes: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"nuxiva-owner-lock-v1:");
    hasher.update(bytes);
    hasher.finalize().into()
}
