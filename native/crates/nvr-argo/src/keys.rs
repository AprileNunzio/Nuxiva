use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use nuxiva_nvr_store::KeyRing;
use zeroize::Zeroizing;

use crate::error::{ArgoError, ArgoResult};

const NONCE_LEN: usize = 24;
const MAX_FILE: u64 = 1_048_576;

pub fn random<const N: usize>() -> ArgoResult<[u8; N]> {
    let mut out = [0u8; N];
    getrandom::fill(&mut out).map_err(|_| ArgoError::Random)?;
    Ok(out)
}

pub fn write_private(path: &Path, data: &[u8]) -> ArgoResult<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, data).map_err(|_| ArgoError::Io)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600)).map_err(|_| ArgoError::Io)?;
    }
    fs::rename(&tmp, path).map_err(|_| ArgoError::Io)
}

pub fn master(path: &Path) -> ArgoResult<Zeroizing<[u8; 32]>> {
    if let Ok(bytes) = fs::read(path) {
        let key: [u8; 32] = bytes.as_slice().try_into().map_err(|_| ArgoError::Crypto)?;
        return Ok(Zeroizing::new(key));
    }
    let key = random::<32>()?;
    write_private(path, &key)?;
    Ok(Zeroizing::new(key))
}

fn to_hex(data: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(data.len().saturating_mul(2));
    for byte in data {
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

fn nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b.saturating_sub(b'0')),
        b'a'..=b'f' => Some(b.saturating_sub(b'a').saturating_add(10)),
        _ => None,
    }
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if bytes.len() % 2 != 0 {
        return None;
    }
    bytes
        .chunks(2)
        .map(|pair| {
            let hi = nibble(*pair.first()?)?;
            let lo = nibble(*pair.get(1)?)?;
            Some(hi.saturating_mul(16).saturating_add(lo))
        })
        .collect()
}

fn wrap(master: &[u8; 32], day: &str, key: &[u8; 32]) -> ArgoResult<String> {
    let nonce = random::<NONCE_LEN>()?;
    let cipher = XChaCha20Poly1305::new_from_slice(master).map_err(|_| ArgoError::Crypto)?;
    let body = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: key,
                aad: day.as_bytes(),
            },
        )
        .map_err(|_| ArgoError::Crypto)?;
    let mut blob = nonce.to_vec();
    blob.extend_from_slice(&body);
    Ok(to_hex(&blob))
}

fn unwrap_key(master: &[u8; 32], day: &str, hex: &str) -> ArgoResult<[u8; 32]> {
    let blob = from_hex(hex).ok_or(ArgoError::Crypto)?;
    let (nonce, body) = blob.split_at_checked(NONCE_LEN).ok_or(ArgoError::Crypto)?;
    let cipher = XChaCha20Poly1305::new_from_slice(master).map_err(|_| ArgoError::Crypto)?;
    let plain = cipher
        .decrypt(
            XNonce::from_slice(nonce),
            Payload {
                msg: body,
                aad: day.as_bytes(),
            },
        )
        .map_err(|_| ArgoError::Crypto)?;
    plain.as_slice().try_into().map_err(|_| ArgoError::Crypto)
}

pub fn load_ring(path: &Path, master: &[u8; 32]) -> ArgoResult<KeyRing> {
    let mut ring = KeyRing::new();
    let Ok(meta) = fs::metadata(path) else {
        return Ok(ring);
    };
    if meta.len() > MAX_FILE {
        return Err(ArgoError::Io);
    }
    let text = fs::read_to_string(path).map_err(|_| ArgoError::Io)?;
    let map: BTreeMap<String, String> =
        serde_json::from_str(&text).map_err(|_| ArgoError::Crypto)?;
    for (day, hex) in map {
        let key = unwrap_key(master, &day, &hex)?;
        ring.install(&day, key).map_err(|_| ArgoError::Crypto)?;
    }
    Ok(ring)
}

pub fn save_ring(path: &Path, ring: &KeyRing, master: &[u8; 32]) -> ArgoResult<()> {
    let mut map = BTreeMap::new();
    for day in ring.days() {
        let key = ring.key(&day).map_err(|_| ArgoError::Crypto)?;
        map.insert(day.clone(), wrap(master, &day, key)?);
    }
    let text = serde_json::to_vec(&map).map_err(|_| ArgoError::Io)?;
    write_private(path, &text)
}

pub fn ensure_day(ring: &mut KeyRing, day: &str) -> ArgoResult<bool> {
    if ring.key(day).is_ok() {
        return Ok(false);
    }
    ring.install(day, random::<32>()?)
        .map_err(|_| ArgoError::Crypto)?;
    Ok(true)
}
