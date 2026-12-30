use ed25519_dalek::{SigningKey, VerifyingKey};
use solar_domain::{SolarError, SolarResult};
use solar_node::signing;

const DOMAIN: &str = "nuxiva.revocations.v1";
const MAX_ENTRIES: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevocationList {
    pub sequence: u64,
    pub entries: Vec<(String, u32)>,
    pub signature: [u8; 64],
}

impl RevocationList {
    fn payload(sequence: u64, entries: &[(String, u32)]) -> Vec<u8> {
        let mut out = sequence.to_le_bytes().to_vec();
        for (id, revision) in entries {
            out.extend_from_slice(id.as_bytes());
            out.push(0);
            out.extend_from_slice(&revision.to_le_bytes());
        }
        out
    }

    pub fn sign(
        sequence: u64,
        mut entries: Vec<(String, u32)>,
        key: &SigningKey,
    ) -> SolarResult<Self> {
        if entries.len() > MAX_ENTRIES
            || entries
                .iter()
                .any(|(id, _)| id.is_empty() || id.contains('\0'))
        {
            return Err(SolarError::invalid("solar.error.profiles.revocation"));
        }
        entries.sort();
        let signature = signing::sign(DOMAIN, key, &Self::payload(sequence, &entries));
        Ok(Self {
            sequence,
            entries,
            signature,
        })
    }

    pub fn verify(&self, authority: &VerifyingKey) -> SolarResult<()> {
        if self.entries.len() > MAX_ENTRIES {
            return Err(SolarError::limit("solar.error.profiles.revocation"));
        }
        signing::verify(
            DOMAIN,
            authority,
            &Self::payload(self.sequence, &self.entries),
            &self.signature,
        )
    }
}
