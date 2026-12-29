use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use solar_domain::{SolarError, SolarResult};

fn framed(domain: &str, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len().saturating_add(domain.len()).saturating_add(1));
    out.extend_from_slice(domain.as_bytes());
    out.push(0);
    out.extend_from_slice(payload);
    out
}

#[must_use]
pub fn sign(domain: &str, key: &SigningKey, payload: &[u8]) -> [u8; 64] {
    key.sign(&framed(domain, payload)).to_bytes()
}

pub fn verify(
    domain: &str,
    key: &VerifyingKey,
    payload: &[u8],
    signature: &[u8; 64],
) -> SolarResult<()> {
    key.verify_strict(&framed(domain, payload), &Signature::from_bytes(signature))
        .map_err(|_| SolarError::crypto("solar.error.node.signature_invalid"))
}
