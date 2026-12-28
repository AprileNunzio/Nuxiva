use std::collections::BTreeSet;

use hmac::{Hmac, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignError {
    Key,
    Signature,
    Stale,
    Replayed,
}

pub fn sign(secret: &[u8], ts_s: u64, body: &[u8]) -> Result<Vec<u8>, SignError> {
    let mut mac = HmacSha256::new_from_slice(secret).map_err(|_| SignError::Key)?;
    mac.update(&ts_s.to_be_bytes());
    mac.update(body);
    Ok(mac.finalize().into_bytes().to_vec())
}

#[derive(Debug, Clone, Default)]
pub struct Replay {
    seen: BTreeSet<Vec<u8>>,
}

pub const MAX_SEEN: usize = 4096;

pub fn verify(
    secret: &[u8],
    ts_s: u64,
    body: &[u8],
    signature: &[u8],
    now_s: u64,
    tolerance_s: u64,
    replay: &mut Replay,
) -> Result<(), SignError> {
    if now_s.abs_diff(ts_s) > tolerance_s {
        return Err(SignError::Stale);
    }
    let mut mac = HmacSha256::new_from_slice(secret).map_err(|_| SignError::Key)?;
    mac.update(&ts_s.to_be_bytes());
    mac.update(body);
    mac.verify_slice(signature)
        .map_err(|_| SignError::Signature)?;
    if replay.seen.contains(signature) {
        return Err(SignError::Replayed);
    }
    if replay.seen.len() >= MAX_SEEN {
        replay.seen.clear();
    }
    replay.seen.insert(signature.to_vec());
    Ok(())
}
