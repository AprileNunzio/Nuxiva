use ed25519_dalek::{SigningKey, VerifyingKey};
use solar_domain::{SolarError, SolarResult};
use solar_node::{SemVer, signing};

const DOMAIN: &str = "nuxiva.driver.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProposalState {
    Proposed,
    Approved,
    Installing,
    Installed,
    RolledBack,
    Rejected,
}

#[derive(Debug, Clone)]
pub struct DriverProposal {
    pub component: String,
    pub version: SemVer,
    pub source_host: String,
    pub hash: [u8; 32],
    signature: [u8; 64],
    state: ProposalState,
    restore_point: Option<String>,
    approver: Option<String>,
    audit: Vec<String>,
}

fn payload(component: &str, version: SemVer, host: &str, hash: &[u8; 32]) -> Vec<u8> {
    let mut out = format!("{component}\0{version}\0{host}\0").into_bytes();
    out.extend_from_slice(hash);
    out
}

#[derive(Debug, Clone)]
pub struct DriverOffer {
    pub component: String,
    pub version: SemVer,
    pub source_host: String,
    pub hash: [u8; 32],
    pub signature: [u8; 64],
}

impl DriverOffer {
    #[must_use]
    pub fn sign(
        authority: &SigningKey,
        component: &str,
        version: SemVer,
        source_host: &str,
        hash: [u8; 32],
    ) -> Self {
        let signature = signing::sign(
            DOMAIN,
            authority,
            &payload(component, version, source_host, &hash),
        );
        Self {
            component: component.to_owned(),
            version,
            source_host: source_host.to_owned(),
            hash,
            signature,
        }
    }
}

impl DriverProposal {
    pub fn propose(
        offer: DriverOffer,
        authority: &VerifyingKey,
        allowed_hosts: &[&str],
    ) -> SolarResult<Self> {
        let DriverOffer {
            component,
            version,
            source_host,
            hash,
            signature,
        } = offer;
        if !allowed_hosts.contains(&source_host.as_str()) {
            return Err(SolarError::denied("solar.error.router.driver_source"));
        }
        signing::verify(
            DOMAIN,
            authority,
            &payload(&component, version, &source_host, &hash),
            &signature,
        )?;
        Ok(Self {
            component,
            version,
            source_host,
            hash,
            signature,
            state: ProposalState::Proposed,
            restore_point: None,
            approver: None,
            audit: vec!["driver.proposed".to_owned()],
        })
    }

    #[must_use]
    pub const fn state(&self) -> ProposalState {
        self.state
    }

    #[must_use]
    pub fn audit(&self) -> &[String] {
        &self.audit
    }

    #[must_use]
    pub const fn signature(&self) -> &[u8; 64] {
        &self.signature
    }

    fn step(&mut self, from: ProposalState, to: ProposalState, note: &str) -> SolarResult<()> {
        if self.state != from {
            return Err(SolarError::conflict("solar.error.router.driver_state"));
        }
        self.state = to;
        self.audit.push(note.to_owned());
        Ok(())
    }

    pub fn approve(&mut self, person: &str) -> SolarResult<()> {
        if person.is_empty() {
            return Err(SolarError::denied("solar.error.router.driver_approver"));
        }
        self.step(
            ProposalState::Proposed,
            ProposalState::Approved,
            "driver.approved",
        )?;
        self.approver = Some(person.to_owned());
        Ok(())
    }

    pub fn reject(&mut self) -> SolarResult<()> {
        self.step(
            ProposalState::Proposed,
            ProposalState::Rejected,
            "driver.rejected",
        )
    }

    pub fn begin_install(&mut self, restore_point: &str, downloaded: &[u8]) -> SolarResult<()> {
        if self.approver.is_none() {
            return Err(SolarError::denied("solar.error.router.driver_approver"));
        }
        if restore_point.is_empty() {
            return Err(SolarError::denied("solar.error.router.driver_restore"));
        }
        if blake3::hash(downloaded) != blake3::Hash::from_bytes(self.hash) {
            return Err(SolarError::integrity("solar.error.router.driver_hash"));
        }
        self.step(
            ProposalState::Approved,
            ProposalState::Installing,
            "driver.installing",
        )?;
        self.restore_point = Some(restore_point.to_owned());
        Ok(())
    }

    pub fn complete(&mut self) -> SolarResult<()> {
        self.step(
            ProposalState::Installing,
            ProposalState::Installed,
            "driver.installed",
        )
    }

    pub fn rollback(&mut self) -> SolarResult<&str> {
        if !matches!(
            self.state,
            ProposalState::Installing | ProposalState::Installed
        ) {
            return Err(SolarError::conflict("solar.error.router.driver_state"));
        }
        self.state = ProposalState::RolledBack;
        self.audit.push("driver.rolled_back".to_owned());
        self.restore_point
            .as_deref()
            .ok_or_else(|| SolarError::not_found("solar.error.router.driver_restore"))
    }
}
