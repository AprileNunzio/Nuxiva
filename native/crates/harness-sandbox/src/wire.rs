use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use harness_core::{HarnessError, HarnessResult};

pub const TIMESTAMP_HEADER: &str = "X-Nuxiva-Timestamp";
pub const SIGNATURE_HEADER: &str = "X-Nuxiva-Signature";
pub const EXECUTE_PATH: &str = "/v1/execute";
pub const STATUS_PATH: &str = "/v1/status";

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes {
        out.push(char::from(
            DIGITS.get(usize::from(byte >> 4)).copied().unwrap_or(b'0'),
        ));
        out.push(char::from(
            DIGITS
                .get(usize::from(byte & 0x0f))
                .copied()
                .unwrap_or(b'0'),
        ));
    }
    out
}

#[must_use]
pub fn key_ok(key: &str) -> bool {
    !key.trim_matches('0').is_empty()
}

pub fn sign(
    key: &str,
    method: &str,
    path: &str,
    timestamp: u64,
    body: &[u8],
) -> HarnessResult<String> {
    if !key_ok(key) {
        return Err(HarnessError::Executor(
            "broker key is not configured".into(),
        ));
    }
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes())
        .map_err(|_| HarnessError::Executor("broker key rejected".into()))?;
    mac.update(method.to_ascii_uppercase().as_bytes());
    mac.update(b"\n");
    mac.update(path.as_bytes());
    mac.update(b"\n");
    mac.update(timestamp.to_string().as_bytes());
    mac.update(b"\n");
    mac.update(Sha256::digest(body).as_slice());
    Ok(hex(&mac.finalize().into_bytes()))
}
