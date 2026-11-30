use std::collections::BTreeMap;
use std::fmt;

use serde::Serialize;
use zeroize::Zeroizing;

use crate::error::{ConsentError, ConsentResult};
use crate::who::Who;

pub const TTL_MS: u64 = 60_000;
pub const MAX_PENDING: usize = 32;
const MAX_KEY_BYTES: usize = 128;
const MAX_CAPABILITY_BYTES: usize = 64;
const MAX_ARGS: usize = 24;
const MAX_ARG_BYTES: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Pending,
    Approved,
    Denied,
}

impl State {
    const fn code(self) -> u8 {
        match self {
            Self::Pending => 0,
            Self::Approved => 1,
            Self::Denied => 2,
        }
    }
}

struct Entry {
    key: String,
    capability: String,
    args: BTreeMap<String, String>,
    who: Who,
    issued_ms: u64,
    state: State,
    tag: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup {
    Missing,
    Pending(String),
    Approved,
    Denied,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct View {
    pub id: String,
    pub capability: String,
    pub args: BTreeMap<String, String>,
    pub expires_in_ms: u64,
}

pub struct Book {
    secret: Zeroizing<[u8; 32]>,
    entries: BTreeMap<String, Entry>,
}

impl fmt::Debug for Book {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Book")
            .field("entries", &self.entries.len())
            .finish_non_exhaustive()
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(
        String::with_capacity(bytes.len().saturating_mul(2)),
        |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        },
    )
}

fn preview(args: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    args.iter()
        .take(MAX_ARGS)
        .map(|(k, v)| {
            let value: String = v.chars().take(MAX_ARG_BYTES).collect();
            (k.chars().take(64).collect(), value)
        })
        .collect()
}

impl Book {
    #[must_use]
    pub fn new(secret: [u8; 32]) -> Self {
        Self {
            secret: Zeroizing::new(secret),
            entries: BTreeMap::new(),
        }
    }

    pub fn random() -> ConsentResult<Self> {
        let mut secret = [0_u8; 32];
        getrandom::fill(&mut secret).map_err(|_| ConsentError::Random)?;
        Ok(Self::new(secret))
    }

    fn tag(&self, id: &str, entry: &Entry) -> [u8; 32] {
        let mut hasher = blake3::Hasher::new_keyed(&self.secret);
        for part in [id, entry.key.as_str(), entry.capability.as_str()] {
            hasher.update(part.as_bytes());
            hasher.update(&[0]);
        }
        for (k, v) in &entry.args {
            hasher.update(k.as_bytes());
            hasher.update(&[1]);
            hasher.update(v.as_bytes());
            hasher.update(&[0]);
        }
        entry.who.feed(&mut hasher);
        hasher.update(&entry.issued_ms.to_le_bytes());
        hasher.update(&[entry.state.code()]);
        *hasher.finalize().as_bytes()
    }

    fn sweep(&mut self, now_ms: u64) {
        self.entries
            .retain(|_, e| now_ms.saturating_sub(e.issued_ms) <= TTL_MS);
    }

    fn intact(&self, id: &str, entry: &Entry) -> bool {
        let expected = self.tag(id, entry);
        let mut diff = 0_u8;
        for (a, b) in expected.iter().zip(entry.tag.iter()) {
            diff |= a ^ b;
        }
        diff == 0
    }

    pub fn lookup(&mut self, key: &str, now_ms: u64) -> ConsentResult<Lookup> {
        self.sweep(now_ms);
        let Some((id, entry)) = self.entries.iter().find(|(_, e)| e.key == key) else {
            return Ok(Lookup::Missing);
        };
        if !self.intact(id, entry) {
            let id = id.clone();
            self.entries.remove(&id);
            return Err(ConsentError::Tampered);
        }
        let (id, state) = (id.clone(), entry.state);
        Ok(match state {
            State::Pending => Lookup::Pending(id),
            State::Approved | State::Denied => {
                self.entries.remove(&id);
                if state == State::Approved {
                    Lookup::Approved
                } else {
                    Lookup::Denied
                }
            }
        })
    }

    pub fn issue(
        &mut self,
        key: &str,
        capability: &str,
        args: &BTreeMap<String, String>,
        who: &Who,
        now_ms: u64,
    ) -> ConsentResult<String> {
        who.validate()?;
        if key.is_empty() || key.len() > MAX_KEY_BYTES {
            return Err(ConsentError::Invalid("key"));
        }
        if capability.is_empty() || capability.len() > MAX_CAPABILITY_BYTES {
            return Err(ConsentError::Invalid("capability"));
        }
        if let Lookup::Pending(id) = self.lookup(key, now_ms)? {
            return Ok(id);
        }
        if self.entries.len() >= MAX_PENDING {
            return Err(ConsentError::Full);
        }
        let mut raw = [0_u8; 32];
        getrandom::fill(&mut raw).map_err(|_| ConsentError::Random)?;
        let id = hex(&raw);
        let mut entry = Entry {
            key: key.to_owned(),
            capability: capability.to_owned(),
            args: preview(args),
            who: who.clone(),
            issued_ms: now_ms,
            state: State::Pending,
            tag: [0; 32],
        };
        entry.tag = self.tag(&id, &entry);
        self.entries.insert(id.clone(), entry);
        Ok(id)
    }

    pub fn decide(&mut self, id: &str, who: &Who, approve: bool, now_ms: u64) -> ConsentResult<()> {
        who.validate()?;
        self.sweep(now_ms);
        let Some(entry) = self.entries.get(id) else {
            return Err(ConsentError::Unknown);
        };
        if !self.intact(id, entry) {
            self.entries.remove(id);
            return Err(ConsentError::Tampered);
        }
        if entry.state != State::Pending {
            return Err(ConsentError::Decided);
        }
        if !who.may_decide(&entry.who) {
            return Err(ConsentError::Mismatch);
        }
        let state = if approve {
            State::Approved
        } else {
            State::Denied
        };
        let mut updated = Entry {
            key: entry.key.clone(),
            capability: entry.capability.clone(),
            args: entry.args.clone(),
            who: entry.who.clone(),
            issued_ms: entry.issued_ms,
            state,
            tag: [0; 32],
        };
        updated.tag = self.tag(id, &updated);
        self.entries.insert(id.to_owned(), updated);
        Ok(())
    }

    #[must_use]
    pub fn pending(&self, who: &Who, now_ms: u64) -> Vec<View> {
        self.entries
            .iter()
            .filter(|(_, e)| e.state == State::Pending && who.may_decide(&e.who))
            .filter_map(|(id, e)| {
                let left = TTL_MS.checked_sub(now_ms.saturating_sub(e.issued_ms))?;
                Some(View {
                    id: id.clone(),
                    capability: e.capability.clone(),
                    args: e.args.clone(),
                    expires_in_ms: left,
                })
            })
            .collect()
    }
}
