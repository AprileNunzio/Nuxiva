use ed25519_dalek::{SigningKey, VerifyingKey};
use solar_domain::{SolarError, SolarResult};
use solar_node::{SemVer, signing};

use crate::scrub::scrub;

const DOMAIN: &str = "nuxiva.report.v1";
const MAX_PROBLEMS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aggregates {
    pub latency_ms: u32,
    pub snr_decidb: u32,
    pub temp_c: u32,
    pub power_mw: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportDraft {
    pub profile_id: String,
    pub profile_revision: u32,
    pub vendor: String,
    pub model: String,
    pub firmware: SemVer,
    pub nuxiva: SemVer,
    pub adapter: SemVer,
    pub suite_passed: bool,
    pub aggregates: Aggregates,
    pub problems: Vec<String>,
    pub comment: Option<String>,
    pub rating: Option<u8>,
}

#[derive(Debug, Clone, Copy)]
pub struct Consent {
    pub opted_in: bool,
    pub minor_profile: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub install_key: [u8; 32],
    pub draft: ReportDraft,
    pub signature: [u8; 64],
}

#[must_use]
pub fn install_id(key: &[u8; 32]) -> [u8; 16] {
    let hash = blake3::hash(key);
    let mut out = [0u8; 16];
    out.copy_from_slice(hash.as_bytes().get(..16).unwrap_or(&[0; 16]));
    out
}

fn problem_ok(code: &str) -> bool {
    let digits = code.strip_prefix("SEC").or_else(|| code.strip_prefix('P'));
    digits.is_some_and(|d| (2..=4).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit()))
}

impl ReportDraft {
    fn payload(&self) -> Vec<u8> {
        let mut out = self.content_bytes();
        if let Some(comment) = &self.comment {
            out.extend_from_slice(comment.as_bytes());
        }
        out.push(self.rating.unwrap_or(0));
        out
    }

    #[must_use]
    pub fn content_bytes(&self) -> Vec<u8> {
        let mut out = format!(
            "{}\0{}\0{}\0{}\0{}\0{}\0{}\0{}\0{}\0",
            self.profile_id,
            self.profile_revision,
            self.vendor,
            self.model,
            self.firmware,
            self.nuxiva,
            self.adapter,
            self.suite_passed,
            self.problems.join(",")
        )
        .into_bytes();
        for value in [
            self.aggregates.latency_ms,
            self.aggregates.snr_decidb,
            self.aggregates.temp_c,
            self.aggregates.power_mw,
        ] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out
    }

    fn clean(mut self) -> SolarResult<Self> {
        if self.problems.len() > MAX_PROBLEMS || !self.problems.iter().all(|p| problem_ok(p)) {
            return Err(SolarError::invalid("solar.error.profiles.problem_code"));
        }
        if self.rating.is_some_and(|r| r > 5) {
            return Err(SolarError::invalid("solar.error.profiles.rating"));
        }
        self.comment = self
            .comment
            .map(|c| scrub(&c))
            .filter(|c| !c.trim().is_empty());
        Ok(self)
    }
}

impl Report {
    pub fn build(draft: ReportDraft, consent: Consent, key: &SigningKey) -> SolarResult<Self> {
        if !consent.opted_in {
            return Err(SolarError::denied("solar.error.profiles.no_consent"));
        }
        if consent.minor_profile {
            return Err(SolarError::denied("solar.error.profiles.minor_data"));
        }
        let draft = draft.clean()?;
        let signature = signing::sign(DOMAIN, key, &draft.payload());
        Ok(Self {
            install_key: key.verifying_key().to_bytes(),
            draft,
            signature,
        })
    }

    pub fn verify(&self) -> SolarResult<()> {
        let key = VerifyingKey::from_bytes(&self.install_key)
            .map_err(|_| SolarError::crypto("solar.error.node.public_key"))?;
        signing::verify(DOMAIN, &key, &self.draft.payload(), &self.signature)
    }

    #[must_use]
    pub fn install_id(&self) -> [u8; 16] {
        install_id(&self.install_key)
    }

    #[must_use]
    pub fn cluster(&self) -> [u8; 32] {
        *blake3::hash(&self.draft.content_bytes()).as_bytes()
    }
}
