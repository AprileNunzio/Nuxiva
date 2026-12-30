use std::collections::BTreeMap;

use ed25519_dalek::{SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};
use solar_node::{CapabilityId, SemVer, signing};

use crate::revocation::RevocationList;

pub const PROFILE_SCHEMA: &str = "profile/1";
const MAX_PROFILE_BYTES: usize = 16 * 1024;
const DOMAIN: &str = "nuxiva.profile.v1";

const CALIBRATION: [(&str, i64, i64); 5] = [
    ("mic_gain_db", -20, 40),
    ("wake_threshold_permille", 300, 990),
    ("thermal_limit_c", 40, 95),
    ("duty_cycle_permille", 10, 1000),
    ("cpu_budget_permille", 50, 1000),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Maturity {
    Draft,
    Verified,
    Confirmed,
    Stable,
    Deprecated,
    Revoked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceMatch {
    pub vendor: String,
    pub model: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    pub ram_kib: u32,
    pub flash_kib: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceProfile {
    pub schema: String,
    pub id: String,
    pub revision: u32,
    pub maturity: Maturity,
    pub device: DeviceMatch,
    pub typical_capabilities: Vec<CapabilityId>,
    pub calibration: BTreeMap<String, i64>,
    pub warnings: Vec<String>,
    pub adapter_hint: String,
    pub budget: Option<Budget>,
}

impl DeviceProfile {
    pub fn parse(bytes: &[u8]) -> SolarResult<Self> {
        if bytes.len() > MAX_PROFILE_BYTES {
            return Err(SolarError::limit("solar.error.profiles.size"));
        }
        let profile: Self = serde_json::from_slice(bytes)
            .map_err(|_| SolarError::invalid("solar.error.profiles.format"))?;
        profile.validate()?;
        Ok(profile)
    }

    fn validate(&self) -> SolarResult<()> {
        let id_ok = !self.id.is_empty()
            && self.id.len() <= 64
            && self
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.');
        if self.schema != PROFILE_SCHEMA || !id_ok || self.revision == 0 {
            return Err(SolarError::invalid("solar.error.profiles.fields"));
        }
        for (name, value) in &self.calibration {
            let range = CALIBRATION.iter().find(|(key, _, _)| key == name);
            match range {
                Some((_, low, high)) if (*low..=*high).contains(value) => {}
                _ => return Err(SolarError::invalid("solar.error.profiles.calibration")),
            }
        }
        if self.warnings.len() > 16 || self.typical_capabilities.len() > 64 {
            return Err(SolarError::limit("solar.error.profiles.too_large"));
        }
        Ok(())
    }

    pub fn to_bytes(&self) -> SolarResult<Vec<u8>> {
        serde_json::to_vec(self).map_err(|_| SolarError::invalid("solar.error.profiles.format"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedProfile {
    pub profile: DeviceProfile,
    pub signature: [u8; 64],
}

impl SignedProfile {
    pub fn sign(profile: DeviceProfile, key: &SigningKey) -> SolarResult<Self> {
        profile.validate()?;
        let signature = signing::sign(DOMAIN, key, &profile.to_bytes()?);
        Ok(Self { profile, signature })
    }

    pub fn verify(&self, key: &VerifyingKey) -> SolarResult<()> {
        signing::verify(DOMAIN, key, &self.profile.to_bytes()?, &self.signature)
    }
}

#[derive(Debug)]
pub struct ProfileStore {
    authority: VerifyingKey,
    installed: BTreeMap<String, SignedProfile>,
    revoked: BTreeMap<String, u32>,
    revocation_sequence: u64,
}

impl ProfileStore {
    #[must_use]
    pub const fn new(authority: VerifyingKey) -> Self {
        Self {
            authority,
            installed: BTreeMap::new(),
            revoked: BTreeMap::new(),
            revocation_sequence: 0,
        }
    }

    pub fn install(&mut self, signed: SignedProfile) -> SolarResult<()> {
        signed.verify(&self.authority)?;
        signed.profile.validate()?;
        let id = signed.profile.id.clone();
        if self
            .revoked
            .get(&id)
            .is_some_and(|rev| signed.profile.revision <= *rev)
        {
            return Err(SolarError::denied("solar.error.profiles.revoked"));
        }
        if let Some(current) = self.installed.get(&id) {
            if signed.profile.revision <= current.profile.revision {
                return Err(SolarError::denied("solar.error.profiles.rollback"));
            }
        }
        self.installed.insert(id, signed);
        Ok(())
    }

    pub fn apply_revocations(&mut self, list: &RevocationList) -> SolarResult<usize> {
        list.verify(&self.authority)?;
        if list.sequence <= self.revocation_sequence {
            return Err(SolarError::denied(
                "solar.error.profiles.revocation_rollback",
            ));
        }
        self.revocation_sequence = list.sequence;
        for (id, revision) in &list.entries {
            let keep = self.revoked.get(id).copied().unwrap_or(0).max(*revision);
            self.revoke(id, keep);
        }
        Ok(list.entries.len())
    }

    pub fn revoke(&mut self, id: &str, revision: u32) {
        self.revoked.insert(id.to_owned(), revision);
        self.installed.remove(id);
    }

    #[must_use]
    pub fn find(&self, vendor: &str, model: &str) -> Option<&DeviceProfile> {
        self.installed
            .values()
            .map(|s| &s.profile)
            .find(|p| p.device.vendor == vendor && p.device.model == model)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.installed.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.installed.is_empty()
    }

    #[must_use]
    pub fn draft_from_manifest(
        vendor: &str,
        model: &str,
        caps: Vec<CapabilityId>,
        firmware: SemVer,
    ) -> DeviceProfile {
        DeviceProfile {
            schema: PROFILE_SCHEMA.to_owned(),
            id: format!("{}-{}-fw{}", slug(vendor), slug(model), firmware.major),
            revision: 1,
            maturity: Maturity::Draft,
            device: DeviceMatch {
                vendor: vendor.to_owned(),
                model: model.to_owned(),
            },
            typical_capabilities: caps,
            calibration: BTreeMap::new(),
            warnings: vec!["solar.profile.warning.draft".to_owned()],
            adapter_hint: String::new(),
            budget: None,
        }
    }
}

fn slug(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect()
}
