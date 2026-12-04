use crate::error::{RemoteError, RemoteResult};

pub const MAX_ID: usize = 63;
pub const MAX_HOST: usize = 253;
pub const MAX_USER: usize = 64;

pub fn id(raw: &str) -> RemoteResult<String> {
    let valid = !raw.is_empty()
        && raw.len() <= MAX_ID
        && raw.bytes().enumerate().all(|(i, b)| {
            b.is_ascii_lowercase()
                || b.is_ascii_digit()
                || (i > 0 && matches!(b, b'.' | b'_' | b'-'))
        });
    if valid {
        Ok(raw.to_owned())
    } else {
        Err(RemoteError::Invalid("remote.invalid.id"))
    }
}

pub fn host(raw: &str) -> RemoteResult<String> {
    let lower = raw.trim().to_ascii_lowercase();
    let first_ok = lower
        .bytes()
        .next()
        .is_some_and(|b| b.is_ascii_alphanumeric());
    let last_ok = lower
        .bytes()
        .last()
        .is_some_and(|b| b.is_ascii_alphanumeric());
    let chars_ok = lower
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':'));
    if lower.len() > MAX_HOST || !first_ok || !last_ok || !chars_ok || lower.contains("..") {
        return Err(RemoteError::Invalid("remote.invalid.host"));
    }
    Ok(lower)
}

pub fn user(raw: &str) -> RemoteResult<String> {
    let first_ok = raw
        .bytes()
        .next()
        .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_');
    let chars_ok = raw
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'@' | b'\\'));
    if raw.len() > MAX_USER || !first_ok || !chars_ok {
        return Err(RemoteError::Invalid("remote.invalid.user"));
    }
    Ok(raw.to_owned())
}

pub fn port(raw: u32) -> RemoteResult<u16> {
    u16::try_from(raw)
        .ok()
        .filter(|p| *p != 0)
        .ok_or(RemoteError::Invalid("remote.invalid.port"))
}
