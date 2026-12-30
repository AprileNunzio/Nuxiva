use std::fs;
use std::path::Path;

use ed25519_dalek::VerifyingKey;

use crate::manifest::Manifest;
use crate::package::{ExportError, Package, verify};

const MAX_FILE: u64 = 512 * 1024 * 1024;

fn read_limited(path: &Path) -> Result<Vec<u8>, ExportError> {
    let meta = fs::metadata(path).map_err(|_| ExportError::Missing)?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return Err(ExportError::Segment);
    }
    fs::read(path).map_err(|_| ExportError::Missing)
}

fn safe_name(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        && !id.starts_with('.')
}

pub fn verify_dir(dir: &Path, public: &VerifyingKey) -> Result<Manifest, ExportError> {
    let manifest_json = read_limited(&dir.join("manifest.json"))?;
    let sig = read_limited(&dir.join("manifest.sig"))?;
    let signature: [u8; 64] = sig
        .as_slice()
        .try_into()
        .map_err(|_| ExportError::Signature)?;
    let parsed: Manifest =
        serde_json::from_slice(&manifest_json).map_err(|_| ExportError::Manifest)?;
    let mut segments = Vec::with_capacity(parsed.segments.len());
    for entry in &parsed.segments {
        if !safe_name(&entry.id) {
            return Err(ExportError::Segment);
        }
        let data = read_limited(&dir.join("segments").join(&entry.id))?;
        segments.push((entry.id.clone(), data));
    }
    verify(
        &Package {
            manifest_json,
            signature,
        },
        public,
        &segments,
    )
}

pub fn parse_public_key(hex: &str) -> Result<VerifyingKey, ExportError> {
    let text = hex.trim();
    if text.len() != 64 || !text.is_ascii() {
        return Err(ExportError::Signature);
    }
    let mut bytes = [0u8; 32];
    for (slot, pair) in bytes.iter_mut().zip(text.as_bytes().chunks(2)) {
        let pair = std::str::from_utf8(pair).map_err(|_| ExportError::Signature)?;
        *slot = u8::from_str_radix(pair, 16).map_err(|_| ExportError::Signature)?;
    }
    VerifyingKey::from_bytes(&bytes).map_err(|_| ExportError::Signature)
}
