use ciborium::value::Value;
use serde::Deserialize;
use solar_domain::{SolarError, SolarResult};

use crate::authdata;
use crate::b64;
use crate::client;
use crate::credential::Credential;

#[derive(Debug, Deserialize)]
struct Body {
    #[serde(rename = "clientDataJSON")]
    client_data: String,
    #[serde(rename = "attestationObject")]
    attestation: String,
}

pub struct Parsed {
    pub challenge: String,
    pub credential: Credential,
}

fn text<'a>(map: &'a [(Value, Value)], key: &str) -> Option<&'a Value> {
    map.iter()
        .find(|(k, _)| k.as_text() == Some(key))
        .map(|(_, v)| v)
}

pub fn parse(body: &[u8], rp_id: &str, origin: &str) -> SolarResult<Parsed> {
    let body: Body = serde_json::from_slice(body)
        .map_err(|_| SolarError::invalid("solar.error.webauthn.body"))?;
    let checked = client::check(&body.client_data, "webauthn.create", origin)?;
    let raw = b64::decode(&body.attestation)?;
    let value: Value = ciborium::de::from_reader(raw.as_slice())
        .map_err(|_| SolarError::invalid("solar.error.webauthn.attestation"))?;
    let Value::Map(map) = value else {
        return Err(SolarError::invalid("solar.error.webauthn.attestation"));
    };
    if text(&map, "fmt").and_then(Value::as_text) != Some("none") {
        return Err(SolarError::denied(
            "solar.error.webauthn.attestation_format",
        ));
    }
    let Some(Value::Bytes(auth_bytes)) = text(&map, "authData") else {
        return Err(SolarError::invalid("solar.error.webauthn.attestation"));
    };
    let auth = authdata::parse(auth_bytes, rp_id)?;
    let attested = authdata::attested(&auth)?;
    Ok(Parsed {
        challenge: checked.challenge,
        credential: Credential {
            user: String::new(),
            id: attested.id,
            public_key: attested.public_key,
            sign_count: auth.counter,
        },
    })
}
