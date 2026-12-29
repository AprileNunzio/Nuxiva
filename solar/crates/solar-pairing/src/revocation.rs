use std::collections::BTreeSet;

use ed25519_dalek::{SigningKey, VerifyingKey};
use solar_domain::{SolarError, SolarResult};
use solar_node::{NodeId, signing};

const DOMAIN: &str = "nuxiva.revocation.v1";
const MAX_ENTRIES: usize = 8192;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevocationList {
    pub version: u64,
    pub serials: BTreeSet<u64>,
    pub nodes: BTreeSet<NodeId>,
    pub signature: [u8; 64],
}

impl RevocationList {
    fn payload(&self) -> Vec<u8> {
        let mut out = self.version.to_le_bytes().to_vec();
        for serial in &self.serials {
            out.extend_from_slice(&serial.to_le_bytes());
        }
        out.push(0xff);
        for node in &self.nodes {
            out.extend_from_slice(node.as_bytes());
        }
        out
    }

    pub fn sign(
        authority: &SigningKey,
        version: u64,
        serials: BTreeSet<u64>,
        nodes: BTreeSet<NodeId>,
    ) -> SolarResult<Self> {
        if serials.len().saturating_add(nodes.len()) > MAX_ENTRIES {
            return Err(SolarError::limit("solar.error.pairing.revocation_size"));
        }
        let mut list = Self {
            version,
            serials,
            nodes,
            signature: [0; 64],
        };
        list.signature = signing::sign(DOMAIN, authority, &list.payload());
        Ok(list)
    }
}

#[derive(Debug, Default)]
pub struct RevocationStore {
    version: u64,
    serials: BTreeSet<u64>,
    nodes: BTreeSet<NodeId>,
}

impl RevocationStore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn apply(&mut self, list: &RevocationList, authority: &VerifyingKey) -> SolarResult<()> {
        signing::verify(DOMAIN, authority, &list.payload(), &list.signature)?;
        if list.version <= self.version {
            return Err(SolarError::denied("solar.error.pairing.revocation_stale"));
        }
        if !self.serials.is_subset(&list.serials) || !self.nodes.is_subset(&list.nodes) {
            return Err(SolarError::denied("solar.error.pairing.revocation_shrinks"));
        }
        self.version = list.version;
        self.serials.clone_from(&list.serials);
        self.nodes.clone_from(&list.nodes);
        Ok(())
    }

    #[must_use]
    pub fn is_revoked(&self, serial: u64, node: &NodeId) -> bool {
        self.serials.contains(&serial) || self.nodes.contains(node)
    }

    #[must_use]
    pub const fn version(&self) -> u64 {
        self.version
    }
}
