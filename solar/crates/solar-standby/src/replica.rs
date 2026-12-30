use ed25519_dalek::{SigningKey, VerifyingKey};
use solar_domain::{SolarError, SolarResult};
use solar_node::signing;

const DOMAIN: &str = "nuxiva.snapshot.v1";
const MAX_STATE: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub epoch: u64,
    pub sequence: u64,
    pub state: Vec<u8>,
    pub signature: [u8; 64],
}

impl Snapshot {
    fn payload(epoch: u64, sequence: u64, state: &[u8]) -> Vec<u8> {
        let mut out = epoch.to_le_bytes().to_vec();
        out.extend_from_slice(&sequence.to_le_bytes());
        out.extend_from_slice(blake3::hash(state).as_bytes());
        out
    }

    pub fn create(
        key: &SigningKey,
        epoch: u64,
        sequence: u64,
        state: Vec<u8>,
    ) -> SolarResult<Self> {
        if state.len() > MAX_STATE {
            return Err(SolarError::limit("solar.error.standby.state_size"));
        }
        let signature = signing::sign(DOMAIN, key, &Self::payload(epoch, sequence, &state));
        Ok(Self {
            epoch,
            sequence,
            state,
            signature,
        })
    }

    fn verify(&self, key: &VerifyingKey) -> SolarResult<()> {
        signing::verify(
            DOMAIN,
            key,
            &Self::payload(self.epoch, self.sequence, &self.state),
            &self.signature,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Standby,
    Primary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failover {
    PrimaryHealthy,
    ProposalPending,
}

#[derive(Debug)]
pub struct Standby {
    primary_key: VerifyingKey,
    last: Option<Snapshot>,
    last_contact_ms: u64,
    timeout_ms: u64,
    epoch: u64,
    role: Role,
    proposal: bool,
    approved_by: Option<String>,
}

impl Standby {
    #[must_use]
    pub const fn new(primary_key: VerifyingKey, timeout_ms: u64, now_ms: u64) -> Self {
        Self {
            primary_key,
            last: None,
            last_contact_ms: now_ms,
            timeout_ms,
            epoch: 0,
            role: Role::Standby,
            proposal: false,
            approved_by: None,
        }
    }

    pub fn apply(&mut self, snapshot: Snapshot, now_ms: u64) -> SolarResult<()> {
        if self.role == Role::Primary {
            return Err(SolarError::denied("solar.error.standby.already_primary"));
        }
        snapshot.verify(&self.primary_key)?;
        let stale = self
            .last
            .as_ref()
            .is_some_and(|l| (snapshot.epoch, snapshot.sequence) <= (l.epoch, l.sequence));
        if stale || snapshot.epoch < self.epoch {
            return Err(SolarError::denied("solar.error.standby.stale"));
        }
        self.epoch = snapshot.epoch;
        self.last = Some(snapshot);
        self.last_contact_ms = now_ms;
        self.proposal = false;
        Ok(())
    }

    pub fn evaluate(&mut self, now_ms: u64) -> Failover {
        if self.role == Role::Standby
            && now_ms.saturating_sub(self.last_contact_ms) > self.timeout_ms
        {
            self.proposal = true;
        }
        if self.proposal {
            Failover::ProposalPending
        } else {
            Failover::PrimaryHealthy
        }
    }

    pub fn approve(&mut self, person: &str) -> SolarResult<()> {
        if !self.proposal || person.is_empty() {
            return Err(SolarError::denied("solar.error.standby.no_proposal"));
        }
        self.approved_by = Some(person.to_owned());
        Ok(())
    }

    pub fn promote(&mut self) -> SolarResult<(u64, Vec<u8>)> {
        if self.approved_by.is_none() {
            return Err(SolarError::denied("solar.error.standby.needs_approval"));
        }
        let state = self
            .last
            .as_ref()
            .map(|s| s.state.clone())
            .ok_or_else(|| SolarError::not_found("solar.error.standby.no_replica"))?;
        self.epoch = self.epoch.saturating_add(1);
        self.role = Role::Primary;
        self.proposal = false;
        Ok((self.epoch, state))
    }

    #[must_use]
    pub const fn role(&self) -> Role {
        self.role
    }

    #[must_use]
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    #[must_use]
    pub const fn proposal_pending(&self) -> bool {
        self.proposal
    }

    #[must_use]
    pub const fn accepts_from_epoch(&self, epoch: u64) -> bool {
        epoch >= self.epoch
    }
}
