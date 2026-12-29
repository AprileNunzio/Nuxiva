use std::collections::BTreeMap;

use solar_domain::{Entropy, SolarError, SolarResult};

pub const IDLE_MS: u64 = 10 * 60 * 1000;
pub const ABSOLUTE_MS: u64 = 4 * 60 * 60 * 1000;
const MAX_SESSIONS: usize = 256;
pub const PER_USER: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Started {
    pub token: String,
    pub evicted: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub user: String,
    pub id: String,
}

#[derive(Debug)]
struct Entry {
    uid: String,
    user: String,
    started_ms: u64,
    last_ms: u64,
    order: u64,
}

#[derive(Debug)]
pub struct SessionStore {
    key: [u8; 32],
    entries: BTreeMap<String, Entry>,
    counter: u64,
}

impl SessionStore {
    #[must_use]
    pub const fn new(key: [u8; 32]) -> Self {
        Self {
            key,
            entries: BTreeMap::new(),
            counter: 0,
        }
    }

    fn id_of(&self, token: &str) -> String {
        blake3::keyed_hash(&self.key, token.as_bytes())
            .to_hex()
            .to_string()
    }

    fn purge(&mut self, now_ms: u64) {
        self.entries.retain(|_, e| {
            now_ms.saturating_sub(e.last_ms) < IDLE_MS
                && now_ms.saturating_sub(e.started_ms) < ABSOLUTE_MS
        });
    }

    pub fn start(
        &mut self,
        uid: &str,
        user: &str,
        now_ms: u64,
        entropy: &dyn Entropy,
    ) -> SolarResult<Started> {
        self.purge(now_ms);
        let evicted = self.evict_oldest(uid);
        if self.entries.len() >= MAX_SESSIONS {
            return Err(SolarError::limit("solar.error.services.sessions_full"));
        }
        let mut raw = [0u8; 32];
        entropy.fill(&mut raw)?;
        let token = blake3::Hash::from_bytes(raw).to_hex().to_string();
        self.counter = self.counter.saturating_add(1);
        self.entries.insert(
            self.id_of(&token),
            Entry {
                uid: uid.to_owned(),
                user: user.to_owned(),
                started_ms: now_ms,
                last_ms: now_ms,
                order: self.counter,
            },
        );
        Ok(Started { token, evicted })
    }

    fn evict_oldest(&mut self, uid: &str) -> usize {
        let mut removed = 0;
        loop {
            let mine: Vec<(&String, (u64, u64))> = self
                .entries
                .iter()
                .filter(|(_, e)| e.uid == uid)
                .map(|(id, e)| (id, (e.started_ms, e.order)))
                .collect();
            if mine.len() < PER_USER {
                return removed;
            }
            let Some(oldest) = mine
                .iter()
                .min_by_key(|(_, started)| *started)
                .map(|(id, _)| (*id).clone())
            else {
                return removed;
            };
            self.entries.remove(&oldest);
            removed = removed.saturating_add(1);
        }
    }

    pub fn touch(&mut self, token: &str, now_ms: u64) -> Option<Session> {
        self.purge(now_ms);
        let id = self.id_of(token);
        let entry = self.entries.get_mut(&id)?;
        entry.last_ms = now_ms;
        Some(Session {
            user: entry.user.clone(),
            id,
        })
    }

    pub fn end(&mut self, token: &str) {
        let id = self.id_of(token);
        self.entries.remove(&id);
    }
}

impl SessionStore {
    pub fn end_uid(&mut self, uid: &str) -> usize {
        let before = self.entries.len();
        self.entries.retain(|_, e| e.uid != uid);
        before.saturating_sub(self.entries.len())
    }
}

impl SessionStore {
    #[must_use]
    pub fn count(&self) -> usize {
        self.entries.len()
    }
}

impl SessionStore {
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}
