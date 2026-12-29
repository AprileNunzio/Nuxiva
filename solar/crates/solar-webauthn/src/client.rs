use serde::Deserialize;
use sha2::{Digest, Sha256};
use solar_domain::{SolarError, SolarResult};

use crate::b64;

#[derive(Debug, Deserialize)]
struct ClientData {
    #[serde(rename = "type")]
    kind: String,
    challenge: String,
    origin: String,
    #[serde(rename = "crossOrigin", default)]
    cross_origin: bool,
}

pub struct Checked {
    pub challenge: String,
    pub hash: [u8; 32],
}

pub fn check(raw_b64: &str, expected_type: &str, origin: &str) -> SolarResult<Checked> {
    let raw = b64::decode(raw_b64)?;
    let data: ClientData = serde_json::from_slice(&raw)
        .map_err(|_| SolarError::invalid("solar.error.webauthn.client_data"))?;
    if data.kind != expected_type || data.cross_origin || data.origin != origin {
        return Err(SolarError::denied("solar.error.webauthn.client_data"));
    }
    Ok(Checked {
        challenge: data.challenge,
        hash: Sha256::digest(&raw).into(),
    })
}
