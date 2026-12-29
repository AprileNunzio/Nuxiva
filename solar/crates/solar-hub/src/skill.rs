use solar_domain::{SolarError, SolarResult};

const MAX_PACKAGE_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone)]
pub struct TrustRoot([u8; 32]);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillPackage {
    pub content: Vec<u8>,
    pub signature: [u8; 32],
}

impl TrustRoot {
    #[must_use]
    pub const fn new(key: [u8; 32]) -> Self {
        Self(key)
    }

    #[must_use]
    pub fn sign(&self, content: &[u8]) -> SkillPackage {
        SkillPackage {
            content: content.to_vec(),
            signature: *blake3::keyed_hash(&self.0, content).as_bytes(),
        }
    }

    pub fn verify(&self, package: &SkillPackage) -> SolarResult<()> {
        if package.content.len() > MAX_PACKAGE_BYTES {
            return Err(SolarError::limit("solar.error.skill.size"));
        }
        let expected = blake3::keyed_hash(&self.0, &package.content);
        if expected == blake3::Hash::from_bytes(package.signature) {
            Ok(())
        } else {
            Err(SolarError::integrity("solar.error.skill.signature"))
        }
    }
}
