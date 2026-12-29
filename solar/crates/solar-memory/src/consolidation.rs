use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

use crate::entry::{MemoryKey, MemoryLevel, MemoryText};
use crate::store::MemoryStore;

const MAX_PENDING: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ProposalId(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalStatus {
    Pending,
    Approved,
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proposal {
    pub id: ProposalId,
    pub level: MemoryLevel,
    pub key: MemoryKey,
    pub text: MemoryText,
    pub status: ProposalStatus,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Consolidator {
    next: u32,
    proposals: Vec<Proposal>,
}

impl Consolidator {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn propose(
        &mut self,
        level: MemoryLevel,
        key: MemoryKey,
        text: MemoryText,
    ) -> SolarResult<ProposalId> {
        if self.pending().count() >= MAX_PENDING {
            return Err(SolarError::limit("solar.error.memory.too_many_proposals"));
        }
        self.next = self.next.saturating_add(1);
        let id = ProposalId(self.next);
        self.proposals.push(Proposal {
            id,
            level,
            key,
            text,
            status: ProposalStatus::Pending,
        });
        Ok(id)
    }

    pub fn pending(&self) -> impl Iterator<Item = &Proposal> {
        self.proposals
            .iter()
            .filter(|p| p.status == ProposalStatus::Pending)
    }

    fn take_pending(&mut self, id: ProposalId) -> SolarResult<&mut Proposal> {
        self.proposals
            .iter_mut()
            .find(|p| p.id == id && p.status == ProposalStatus::Pending)
            .ok_or_else(|| SolarError::not_found("solar.error.memory.proposal"))
    }

    pub fn approve(
        &mut self,
        id: ProposalId,
        store: &mut MemoryStore,
        at_ms: u64,
    ) -> SolarResult<u32> {
        let proposal = self.take_pending(id)?;
        let number = store.put(proposal.level, &proposal.key, proposal.text.clone(), at_ms)?;
        proposal.status = ProposalStatus::Approved;
        Ok(number)
    }

    pub fn reject(&mut self, id: ProposalId) -> SolarResult<()> {
        self.take_pending(id)?.status = ProposalStatus::Rejected;
        Ok(())
    }
}
