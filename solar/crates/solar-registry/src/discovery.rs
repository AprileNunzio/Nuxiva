use std::collections::{BTreeMap, BTreeSet};

use ed25519_dalek::{SigningKey, VerifyingKey};
use solar_domain::{SolarError, SolarResult};
use solar_node::{NodeId, SUPPORTED_MAJORS, signing};

const DOMAIN: &str = "nuxiva.announce.v1";
const MAX_SEEN: usize = 4096;
const MAX_INTERFACE: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Announce {
    pub major: u16,
    pub public_key: [u8; 32],
    pub interface: String,
    pub seq: u64,
    pub signature: [u8; 64],
}

impl Announce {
    fn payload(major: u16, key: &[u8; 32], interface: &str, seq: u64) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&major.to_le_bytes());
        out.extend_from_slice(key);
        out.extend_from_slice(&seq.to_le_bytes());
        out.extend_from_slice(interface.as_bytes());
        out
    }

    #[must_use]
    pub fn create(key: &SigningKey, major: u16, interface: &str, seq: u64) -> Self {
        let public_key = key.verifying_key().to_bytes();
        let signature = signing::sign(
            DOMAIN,
            key,
            &Self::payload(major, &public_key, interface, seq),
        );
        Self {
            major,
            public_key,
            interface: interface.to_owned(),
            seq,
            signature,
        }
    }

    #[must_use]
    pub fn node_id(&self) -> NodeId {
        NodeId::from_public_key(&self.public_key)
    }
}

#[derive(Debug)]
pub struct DiscoveryFilter {
    allowed: BTreeSet<String>,
    window_ms: u64,
    max_per_window: u32,
    seen: BTreeMap<NodeId, u64>,
    window_start: BTreeMap<String, (u64, u32)>,
    rejected: u64,
}

impl DiscoveryFilter {
    #[must_use]
    pub fn new(allowed: &[&str], window_ms: u64, max_per_window: u32) -> Self {
        Self {
            allowed: allowed.iter().map(|s| (*s).to_owned()).collect(),
            window_ms,
            max_per_window,
            seen: BTreeMap::new(),
            window_start: BTreeMap::new(),
            rejected: 0,
        }
    }

    #[must_use]
    pub const fn rejected(&self) -> u64 {
        self.rejected
    }

    pub fn accept(&mut self, announce: &Announce, now_ms: u64) -> SolarResult<NodeId> {
        let result = self.check(announce, now_ms);
        if result.is_err() {
            self.rejected = self.rejected.saturating_add(1);
        }
        result
    }

    fn check(&mut self, announce: &Announce, now_ms: u64) -> SolarResult<NodeId> {
        if announce.interface.is_empty()
            || announce.interface.len() > MAX_INTERFACE
            || !self.allowed.contains(&announce.interface)
        {
            return Err(SolarError::denied("solar.error.discovery.interface"));
        }
        if announce.major < SUPPORTED_MAJORS.min || announce.major > SUPPORTED_MAJORS.max {
            return Err(SolarError::invalid("solar.error.discovery.version"));
        }
        self.rate_limit(&announce.interface, now_ms)?;
        let key = VerifyingKey::from_bytes(&announce.public_key)
            .map_err(|_| SolarError::crypto("solar.error.discovery.key"))?;
        let payload = Announce::payload(
            announce.major,
            &announce.public_key,
            &announce.interface,
            announce.seq,
        );
        signing::verify(DOMAIN, &key, &payload, &announce.signature)?;
        let id = announce.node_id();
        if let Some(last) = self.seen.get(&id) {
            if announce.seq <= *last {
                return Err(SolarError::denied("solar.error.discovery.replay"));
            }
        } else if self.seen.len() >= MAX_SEEN {
            return Err(SolarError::limit("solar.error.discovery.table_full"));
        }
        self.seen.insert(id, announce.seq);
        Ok(id)
    }

    fn rate_limit(&mut self, interface: &str, now_ms: u64) -> SolarResult<()> {
        let entry = self
            .window_start
            .entry(interface.to_owned())
            .or_insert((now_ms, 0));
        if now_ms.saturating_sub(entry.0) >= self.window_ms {
            *entry = (now_ms, 0);
        }
        entry.1 = entry.1.saturating_add(1);
        if entry.1 > self.max_per_window {
            return Err(SolarError::limit("solar.error.discovery.rate"));
        }
        Ok(())
    }
}
