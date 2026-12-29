use ed25519_dalek::{SigningKey, VerifyingKey};
use solar_domain::{SolarError, SolarResult};
use solar_node::{SemVer, signing};

const DOMAIN: &str = "nuxiva.update.v1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedUpdate {
    pub component: String,
    pub version: SemVer,
    pub image_hash: [u8; 32],
    pub signature: [u8; 64],
}

impl SignedUpdate {
    fn payload(component: &str, version: SemVer, hash: &[u8; 32]) -> Vec<u8> {
        let mut out = component.as_bytes().to_vec();
        out.push(0);
        out.extend_from_slice(&version.major.to_le_bytes());
        out.extend_from_slice(&version.minor.to_le_bytes());
        out.extend_from_slice(&version.patch.to_le_bytes());
        out.extend_from_slice(hash);
        out
    }

    #[must_use]
    pub fn sign(authority: &SigningKey, component: &str, version: SemVer, image: &[u8]) -> Self {
        let image_hash = *blake3::hash(image).as_bytes();
        let signature = signing::sign(
            DOMAIN,
            authority,
            &Self::payload(component, version, &image_hash),
        );
        Self {
            component: component.to_owned(),
            version,
            image_hash,
            signature,
        }
    }

    pub fn accept(
        &self,
        authority: &VerifyingKey,
        component: &str,
        installed: SemVer,
        image: &[u8],
    ) -> SolarResult<()> {
        if self.component != component {
            return Err(SolarError::denied("solar.error.pairing.update_component"));
        }
        signing::verify(
            DOMAIN,
            authority,
            &Self::payload(&self.component, self.version, &self.image_hash),
            &self.signature,
        )?;
        if self.version <= installed {
            return Err(SolarError::denied("solar.error.pairing.update_rollback"));
        }
        if blake3::hash(image) != blake3::Hash::from_bytes(self.image_hash) {
            return Err(SolarError::integrity("solar.error.pairing.update_hash"));
        }
        Ok(())
    }
}
