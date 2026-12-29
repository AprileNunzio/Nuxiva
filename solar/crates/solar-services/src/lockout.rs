use std::collections::BTreeMap;

pub const MAX_FAILURES: u32 = 5;
pub const LOCK_MS: u64 = 15 * 60 * 1000;
const MAX_TRACKED: usize = 1024;

#[derive(Debug, Default)]
pub struct Lockout {
    entries: BTreeMap<String, (u32, u64)>,
}

fn key(user: &str) -> String {
    crate::audit::clean(&user.to_ascii_lowercase())
}

impl Lockout {
    #[must_use]
    pub fn is_locked(&mut self, user: &str, now_ms: u64) -> bool {
        let key = key(user);
        let Some((_, until)) = self.entries.get(&key).copied() else {
            return false;
        };
        if until != 0 && now_ms >= until {
            self.entries.remove(&key);
            return false;
        }
        until != 0
    }

    pub fn failure(&mut self, user: &str, now_ms: u64) {
        if self.entries.len() >= MAX_TRACKED {
            self.entries.retain(|_, (_, until)| *until > now_ms);
        }
        if self.entries.len() >= MAX_TRACKED {
            return;
        }
        let entry = self.entries.entry(key(user)).or_insert((0, 0));
        entry.0 = entry.0.saturating_add(1);
        if entry.0 >= MAX_FAILURES {
            entry.1 = now_ms.saturating_add(LOCK_MS);
        }
    }

    pub fn success(&mut self, user: &str) {
        self.entries.remove(&key(user));
    }
}
