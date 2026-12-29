use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

use crate::version::Version;

const DOMAIN: &[u8] = b"nuxiva.solar.app.v1\n";
const MAX_CAPABILITIES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppKind {
    Service,
    Page,
    Library,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppManifest {
    pub id: String,
    pub name_key: String,
    pub version: Version,
    pub kind: AppKind,
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SignedManifest {
    pub manifest: AppManifest,
    pub signature: [u8; 64],
}

fn id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'))
}

impl AppManifest {
    pub fn validate(&self) -> SolarResult<()> {
        if !id_ok(&self.id) || self.name_key.is_empty() || self.name_key.len() > 96 {
            return Err(SolarError::invalid("solar.error.apps.manifest"));
        }
        if self.capabilities.len() > MAX_CAPABILITIES || self.capabilities.iter().any(|c| !id_ok(c))
        {
            return Err(SolarError::invalid("solar.error.apps.capability"));
        }
        Ok(())
    }

    fn signing_bytes(&self) -> SolarResult<Vec<u8>> {
        let mut bytes = DOMAIN.to_vec();
        bytes.extend(
            serde_json::to_vec(self)
                .map_err(|_| SolarError::invalid("solar.error.apps.manifest"))?,
        );
        Ok(bytes)
    }

    pub fn sign(self, key: &SigningKey) -> SolarResult<SignedManifest> {
        self.validate()?;
        let signature = key.sign(&self.signing_bytes()?).to_bytes();
        Ok(SignedManifest {
            manifest: self,
            signature,
        })
    }
}

impl SignedManifest {
    pub fn verify(&self, trusted: &VerifyingKey) -> SolarResult<()> {
        self.manifest.validate()?;
        trusted
            .verify(
                &self.manifest.signing_bytes()?,
                &Signature::from_bytes(&self.signature),
            )
            .map_err(|_| SolarError::denied("solar.error.apps.signature"))
    }
}
