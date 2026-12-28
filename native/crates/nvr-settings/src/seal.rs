use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};

use crate::error::{SettingsError, SettingsResult};
use crate::migrate::{MAX_BYTES, load};
use crate::model::NvrSettings;

pub const NONCE_LEN: usize = 24;
const AAD: &[u8] = b"nuxiva.nvr.settings.v1";

pub fn seal(
    settings: &NvrSettings,
    key: &[u8; 32],
    nonce: &[u8; NONCE_LEN],
) -> SettingsResult<Vec<u8>> {
    settings.validate()?;
    let plain = serde_json::to_vec(settings).map_err(|_| SettingsError::Invalid)?;
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| SettingsError::Crypto)?;
    let body = cipher
        .encrypt(
            XNonce::from_slice(nonce),
            Payload {
                msg: &plain,
                aad: AAD,
            },
        )
        .map_err(|_| SettingsError::Crypto)?;
    let mut out = Vec::with_capacity(NONCE_LEN.saturating_add(body.len()));
    out.extend_from_slice(nonce);
    out.extend_from_slice(&body);
    Ok(out)
}

pub fn open(blob: &[u8], key: &[u8; 32]) -> SettingsResult<NvrSettings> {
    if blob.len() > MAX_BYTES.saturating_add(64) {
        return Err(SettingsError::TooLarge);
    }
    let (nonce, body) = blob
        .split_at_checked(NONCE_LEN)
        .ok_or(SettingsError::Crypto)?;
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| SettingsError::Crypto)?;
    let plain = cipher
        .decrypt(
            XNonce::from_slice(nonce),
            Payload {
                msg: body,
                aad: AAD,
            },
        )
        .map_err(|_| SettingsError::Crypto)?;
    load(&plain)
}
