use serde_json::json;
use solar_domain::{Entropy, SolarError, SolarResult};

use crate::b64;
use crate::credential::Credential;
use crate::login;
use crate::pending::{Pending, Purpose};
use crate::register;

const MAX_CREDENTIALS: usize = 8;

#[derive(Debug, Clone)]
pub struct RelyingParty {
    pub id: String,
    pub origin: String,
    pub name: String,
}

#[derive(Debug)]
pub struct WebAuthn {
    rp: RelyingParty,
    credentials: Vec<Credential>,
    pending: Pending,
}

impl WebAuthn {
    #[must_use]
    pub fn new(rp: RelyingParty, credentials: Vec<Credential>) -> Self {
        Self {
            rp,
            credentials,
            pending: Pending::default(),
        }
    }

    #[must_use]
    pub fn credentials(&self) -> &[Credential] {
        &self.credentials
    }

    #[must_use]
    pub fn enrolled(&self) -> bool {
        !self.credentials.is_empty()
    }

    #[must_use]
    pub fn devices(&self, user: &str) -> usize {
        self.credentials.iter().filter(|c| c.user == user).count()
    }

    pub fn forget(&mut self, id: &[u8]) {
        self.credentials.retain(|c| c.id != id);
    }

    pub fn replace_credentials(&mut self, credentials: Vec<Credential>) {
        self.credentials = credentials;
    }

    pub fn remove_user(&mut self, user: &str) {
        self.credentials.retain(|c| c.user != user);
    }

    fn descriptors(&self, user: &str) -> Vec<serde_json::Value> {
        self.credentials
            .iter()
            .filter(|c| c.user == user)
            .map(|c| json!({ "type": "public-key", "id": b64::encode(&c.id) }))
            .collect()
    }

    pub fn begin_register(
        &mut self,
        user: &str,
        display_name: &str,
        entropy: &dyn Entropy,
        now_ms: u64,
    ) -> SolarResult<String> {
        if self.devices(user) >= MAX_CREDENTIALS {
            return Err(SolarError::limit("solar.error.webauthn.too_many"));
        }
        let challenge = self
            .pending
            .issue(Purpose::Register, user, entropy, now_ms)?;
        Ok(json!({
            "publicKey": {
                "rp": { "id": self.rp.id, "name": self.rp.name },
                "user": {
                    "id": b64::encode(user.as_bytes()),
                    "name": display_name,
                    "displayName": display_name,
                },
                "challenge": challenge,
                "pubKeyCredParams": [{ "type": "public-key", "alg": -7 }],
                "timeout": 60_000,
                "attestation": "none",
                "excludeCredentials": self.descriptors(user),
                "authenticatorSelection": {
                    "residentKey": "required",
                    "requireResidentKey": true,
                    "userVerification": "required",
                },
            }
        })
        .to_string())
    }

    pub fn finish_register(&mut self, body: &[u8], now_ms: u64) -> SolarResult<&Credential> {
        let mut parsed = register::parse(body, &self.rp.id, &self.rp.origin)?;
        parsed.credential.user =
            self.pending
                .consume(Purpose::Register, &parsed.challenge, now_ms)?;
        if self
            .credentials
            .iter()
            .any(|c| c.id == parsed.credential.id)
        {
            return Err(SolarError::conflict("solar.error.webauthn.duplicate"));
        }
        self.credentials.push(parsed.credential);
        self.credentials
            .last()
            .ok_or_else(|| SolarError::integrity("solar.error.webauthn.state"))
    }

    pub fn begin_login(&mut self, entropy: &dyn Entropy, now_ms: u64) -> SolarResult<String> {
        if !self.enrolled() {
            return Err(SolarError::not_found("solar.error.webauthn.not_enrolled"));
        }
        let challenge = self.pending.issue(Purpose::Login, "", entropy, now_ms)?;
        Ok(json!({
            "publicKey": {
                "challenge": challenge,
                "rpId": self.rp.id,
                "timeout": 60_000,
                "userVerification": "required",
            }
        })
        .to_string())
    }

    pub fn finish_login(&mut self, body: &[u8], now_ms: u64) -> SolarResult<&Credential> {
        let assertion = login::parse(body, &self.rp.id, &self.rp.origin)?;
        self.pending
            .consume(Purpose::Login, &assertion.challenge, now_ms)?;
        let index = self
            .credentials
            .iter()
            .position(|c| c.id == assertion.credential_id)
            .ok_or_else(|| SolarError::denied("solar.error.webauthn.unknown_credential"))?;
        let stored = self
            .credentials
            .get_mut(index)
            .ok_or_else(|| SolarError::integrity("solar.error.webauthn.state"))?;
        assertion.verify_with(&stored.public_key)?;
        if (stored.sign_count != 0 || assertion.counter != 0)
            && assertion.counter <= stored.sign_count
        {
            return Err(SolarError::denied("solar.error.webauthn.counter"));
        }
        stored.sign_count = assertion.counter;
        Ok(stored)
    }
}
