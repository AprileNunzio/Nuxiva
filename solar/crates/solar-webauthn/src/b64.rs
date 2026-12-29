use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use solar_domain::{SolarError, SolarResult};

#[must_use]
pub fn encode(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn decode(text: &str) -> SolarResult<Vec<u8>> {
    URL_SAFE_NO_PAD
        .decode(text)
        .map_err(|_| SolarError::invalid("solar.error.webauthn.base64"))
}
