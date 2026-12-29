use std::collections::{BTreeMap, BTreeSet, VecDeque};

use solar_domain::{SolarError, SolarResult};

const MAX_PENDING: usize = 1024;
const SEEN_WINDOW: usize = 4096;

#[derive(Debug, Clone, Copy)]
pub struct Backoff {
    pub base_ms: u64,
    pub cap_ms: u64,
    pub max_attempts: u8,
}

#[derive(Debug, Clone, Copy)]
struct Pending {
    attempts: u8,
    next_ms: u64,
}

#[derive(Debug)]
pub struct Outbound {
    policy: Backoff,
    pending: BTreeMap<u64, Pending>,
}

impl Outbound {
    #[must_use]
    pub const fn new(policy: Backoff) -> Self {
        Self {
            policy,
            pending: BTreeMap::new(),
        }
    }

    fn delay(&self, attempts: u8, jitter: u32) -> u64 {
        let exp = self
            .policy
            .base_ms
            .saturating_mul(1u64 << u32::from(attempts.min(20)))
            .min(self.policy.cap_ms);
        let spread = exp / 4;
        let extra = u64::from(jitter).checked_rem(spread).unwrap_or(0);
        exp.saturating_add(extra)
    }

    pub fn track(&mut self, id: u64, now_ms: u64, jitter: u32) -> SolarResult<()> {
        if self.pending.len() >= MAX_PENDING {
            return Err(SolarError::limit("solar.error.wire.pending_full"));
        }
        let next_ms = now_ms.saturating_add(self.delay(0, jitter));
        self.pending.insert(
            id,
            Pending {
                attempts: 0,
                next_ms,
            },
        );
        Ok(())
    }

    pub fn ack(&mut self, id: u64) -> bool {
        self.pending.remove(&id).is_some()
    }

    pub fn due(&mut self, now_ms: u64, jitter: u32) -> (Vec<u64>, Vec<u64>) {
        let mut resend = Vec::new();
        let mut failed = Vec::new();
        let ids: Vec<u64> = self
            .pending
            .iter()
            .filter(|(_, p)| p.next_ms <= now_ms)
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            let Some(entry) = self.pending.get(&id).copied() else {
                continue;
            };
            let attempts = entry.attempts.saturating_add(1);
            if attempts >= self.policy.max_attempts {
                self.pending.remove(&id);
                failed.push(id);
            } else {
                let next_ms = now_ms.saturating_add(self.delay(attempts, jitter));
                self.pending.insert(id, Pending { attempts, next_ms });
                resend.push(id);
            }
        }
        (resend, failed)
    }

    #[must_use]
    pub fn in_flight(&self) -> usize {
        self.pending.len()
    }
}

#[derive(Debug, Default)]
pub struct Dedup {
    seen: BTreeSet<u64>,
    order: VecDeque<u64>,
}

impl Dedup {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn first_time(&mut self, id: u64) -> bool {
        if !self.seen.insert(id) {
            return false;
        }
        self.order.push_back(id);
        if self.order.len() > SEEN_WINDOW {
            if let Some(old) = self.order.pop_front() {
                self.seen.remove(&old);
            }
        }
        true
    }
}
