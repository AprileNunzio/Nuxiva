use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const MIN_TTL: u32 = 30;
pub const MAX_TTL: u32 = 3600;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Key {
    pub name: String,
    pub qtype: u16,
    pub qclass: u16,
    pub edns: bool,
}

#[derive(Debug)]
struct Entry {
    response: Vec<u8>,
    ttl_at: Vec<usize>,
    expires: Instant,
}

#[derive(Debug)]
pub struct Cache {
    capacity: usize,
    map: Mutex<HashMap<Key, Entry>>,
}

impl Cache {
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(16),
            map: Mutex::new(HashMap::new()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<Key, Entry>> {
        match self.map.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    #[must_use]
    pub fn get(&self, key: &Key, now: Instant) -> Option<Vec<u8>> {
        let mut map = self.lock();
        let entry = map.get(key)?;
        if entry.expires <= now {
            map.remove(key);
            return None;
        }
        let left = u32::try_from(entry.expires.saturating_duration_since(now).as_secs()).ok()?;
        let mut response = entry.response.clone();
        for at in &entry.ttl_at {
            let end = at.checked_add(4)?;
            response
                .get_mut(*at..end)?
                .copy_from_slice(&left.max(1).to_be_bytes());
        }
        Some(response)
    }

    pub fn put(&self, key: Key, response: Vec<u8>, ttl_at: Vec<usize>, ttl: u32, now: Instant) {
        let ttl = ttl.clamp(MIN_TTL, MAX_TTL);
        let Some(expires) = now.checked_add(Duration::from_secs(u64::from(ttl))) else {
            return;
        };
        let mut map = self.lock();
        if map.len() >= self.capacity {
            map.retain(|_, entry| entry.expires > now);
        }
        if map.len() >= self.capacity {
            let victim = map.keys().next().cloned();
            if let Some(victim) = victim {
                map.remove(&victim);
            }
        }
        map.insert(
            key,
            Entry {
                response,
                ttl_at,
                expires,
            },
        );
    }

    pub fn clear(&self) {
        self.lock().clear();
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.lock().len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
