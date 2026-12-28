use core::fmt;
use std::sync::Arc;

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use solar_domain::{Entropy, SolarError, SolarResult};

use crate::key::{Key, KeySource};

const VERSION: u8 = 1;
const NONCE_LEN: usize = 24;
const TAG_LEN: usize = 16;
pub const OVERHEAD: usize = 1 + NONCE_LEN + TAG_LEN;

pub struct Vault {
    cipher: XChaCha20Poly1305,
    entropy: Arc<dyn Entropy>,
}

impl fmt::Debug for Vault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Vault(redacted)")
    }
}

impl Vault {
    pub fn new(key: &Key, entropy: Arc<dyn Entropy>) -> SolarResult<Self> {
        let cipher = XChaCha20Poly1305::new_from_slice(key.expose())
            .map_err(|_| SolarError::crypto("solar.error.vault.key"))?;
        Ok(Self { cipher, entropy })
    }

    pub fn from_source(source: &dyn KeySource, entropy: Arc<dyn Entropy>) -> SolarResult<Self> {
        Self::new(&source.key()?, entropy)
    }

    pub fn seal(&self, aad: &[u8], plaintext: &[u8]) -> SolarResult<Vec<u8>> {
        let mut nonce = [0u8; NONCE_LEN];
        self.entropy.fill(&mut nonce)?;
        let sealed = self
            .cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .map_err(|_| SolarError::crypto("solar.error.vault.seal"))?;
        let mut out = Vec::with_capacity(sealed.len().saturating_add(1).saturating_add(NONCE_LEN));
        out.push(VERSION);
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&sealed);
        Ok(out)
    }

    pub fn open(&self, aad: &[u8], blob: &[u8]) -> SolarResult<Vec<u8>> {
        let (version, rest) = blob
            .split_first()
            .ok_or(SolarError::integrity("solar.error.vault.truncated"))?;
        if *version != VERSION {
            return Err(SolarError::integrity("solar.error.vault.version"));
        }
        let (nonce, body) = rest
            .split_at_checked(NONCE_LEN)
            .ok_or(SolarError::integrity("solar.error.vault.truncated"))?;
        if body.len() < TAG_LEN {
            return Err(SolarError::integrity("solar.error.vault.truncated"));
        }
        self.cipher
            .decrypt(XNonce::from_slice(nonce), Payload { msg: body, aad })
            .map_err(|_| SolarError::integrity("solar.error.vault.open"))
    }
}
