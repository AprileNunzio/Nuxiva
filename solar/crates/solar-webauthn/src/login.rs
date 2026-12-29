use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{Signature, VerifyingKey};
use serde::Deserialize;
use solar_domain::{SolarError, SolarResult};

use crate::authdata;
use crate::b64;
use crate::client;

#[derive(Debug, Deserialize)]
struct Body {
    id: String,
    #[serde(rename = "clientDataJSON")]
    client_data: String,
    #[serde(rename = "authenticatorData")]
    authenticator_data: String,
    signature: String,
}

#[derive(Debug)]
pub struct Assertion {
    pub challenge: String,
    pub credential_id: Vec<u8>,
    pub counter: u32,
    message: Vec<u8>,
    signature_der: Vec<u8>,
}

impl Assertion {
    pub fn verify_with(&self, public_key: &[u8]) -> SolarResult<()> {
        let key = VerifyingKey::from_sec1_bytes(public_key)
            .map_err(|_| SolarError::crypto("solar.error.webauthn.public_key"))?;
        let signature = Signature::from_der(&self.signature_der)
            .map_err(|_| SolarError::invalid("solar.error.webauthn.signature"))?;
        key.verify(&self.message, &signature)
            .map_err(|_| SolarError::denied("solar.error.webauthn.signature"))
    }
}

pub fn parse(body: &[u8], rp_id: &str, origin: &str) -> SolarResult<Assertion> {
    let body: Body = serde_json::from_slice(body)
        .map_err(|_| SolarError::invalid("solar.error.webauthn.body"))?;
    let checked = client::check(&body.client_data, "webauthn.get", origin)?;
    let auth_bytes = b64::decode(&body.authenticator_data)?;
    let auth = authdata::parse(&auth_bytes, rp_id)?;
    let mut message = auth_bytes.clone();
    message.extend_from_slice(&checked.hash);
    Ok(Assertion {
        challenge: checked.challenge,
        credential_id: b64::decode(&body.id)?,
        counter: auth.counter,
        message,
        signature_der: b64::decode(&body.signature)?,
    })
}
