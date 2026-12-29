use std::collections::BTreeMap;

use solar_domain::{SolarError, SolarResult};
use solar_node::NodeId;

const MAX_PEERS: usize = 4096;

#[derive(Debug, Clone, Copy, Default)]
pub struct ReplayGuard {
    highest: u64,
    seen: u64,
    started: bool,
}

impl ReplayGuard {
    pub fn accept(&mut self, counter: u64) -> SolarResult<()> {
        if !self.started {
            self.started = true;
            self.highest = counter;
            self.seen = 1;
            return Ok(());
        }
        if counter > self.highest {
            let shift = counter.saturating_sub(self.highest);
            self.seen = if shift >= 64 { 0 } else { self.seen << shift };
            self.seen |= 1;
            self.highest = counter;
            return Ok(());
        }
        let age = self.highest.saturating_sub(counter);
        if age >= 64 {
            return Err(SolarError::denied("solar.error.pairing.replay"));
        }
        let bit = 1u64 << age;
        if self.seen & bit != 0 {
            return Err(SolarError::denied("solar.error.pairing.replay"));
        }
        self.seen |= bit;
        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct ReplayTable {
    peers: BTreeMap<NodeId, ReplayGuard>,
}

impl ReplayTable {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn accept(&mut self, peer: &NodeId, counter: u64) -> SolarResult<()> {
        if !self.peers.contains_key(peer) && self.peers.len() >= MAX_PEERS {
            return Err(SolarError::limit("solar.error.pairing.replay_table"));
        }
        self.peers.entry(*peer).or_default().accept(counter)
    }

    pub fn forget(&mut self, peer: &NodeId) {
        self.peers.remove(peer);
    }
}
