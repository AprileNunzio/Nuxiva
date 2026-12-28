use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use sha2::{Digest, Sha256};

use crate::manifest::{Manifest, SegmentHash};

pub const MAX_SEGMENTS: usize = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportError {
    Manifest,
    Signature,
    Segment,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub manifest_json: Vec<u8>,
    pub signature: [u8; 64],
}

fn hex(data: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for byte in Sha256::digest(data) {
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

pub fn build(
    mut manifest: Manifest,
    segments: &[(String, Vec<u8>)],
    key: &SigningKey,
) -> Result<Package, ExportError> {
    if segments.is_empty() || segments.len() > MAX_SEGMENTS {
        return Err(ExportError::Segment);
    }
    manifest.segments = segments
        .iter()
        .map(|(id, data)| SegmentHash {
            id: id.clone(),
            sha256: hex(data),
        })
        .collect();
    let manifest_json = serde_json::to_vec(&manifest).map_err(|_| ExportError::Manifest)?;
    let signature = key.sign(&manifest_json).to_bytes();
    Ok(Package {
        manifest_json,
        signature,
    })
}

pub fn verify(
    package: &Package,
    public: &VerifyingKey,
    segments: &[(String, Vec<u8>)],
) -> Result<Manifest, ExportError> {
    let signature = Signature::from_bytes(&package.signature);
    public
        .verify(&package.manifest_json, &signature)
        .map_err(|_| ExportError::Signature)?;
    let manifest: Manifest =
        serde_json::from_slice(&package.manifest_json).map_err(|_| ExportError::Manifest)?;
    for expected in &manifest.segments {
        let (_, data) = segments
            .iter()
            .find(|(id, _)| *id == expected.id)
            .ok_or(ExportError::Missing)?;
        if hex(data) != expected.sha256 {
            return Err(ExportError::Segment);
        }
    }
    Ok(manifest)
}
