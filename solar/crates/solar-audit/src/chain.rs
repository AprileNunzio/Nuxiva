use ed25519_dalek::{Signer, SigningKey};

use crate::entry::{Entry, GENESIS};
use crate::hex;

const MAX_FIELD: usize = 128;

#[derive(Debug)]
pub struct Chain {
    key: SigningKey,
    last: String,
    next: u64,
}

fn clean(field: &str) -> String {
    field
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_FIELD)
        .collect()
}

impl Chain {
    #[must_use]
    pub fn new(key: SigningKey) -> Self {
        Self {
            key,
            last: GENESIS.to_owned(),
            next: 0,
        }
    }

    #[must_use]
    pub fn resume(key: SigningKey, tail: Option<&Entry>) -> Self {
        match tail {
            Some(entry) => Self {
                key,
                last: entry.hash.clone(),
                next: entry.seq.saturating_add(1),
            },
            None => Self::new(key),
        }
    }

    pub fn append(&mut self, ts_ms: u64, actor: &str, action: &str, target: &str) -> Entry {
        let (actor, action, target) = (clean(actor), clean(action), clean(target));
        let hash = Entry::digest(self.next, ts_ms, &actor, &action, &target, &self.last);
        let sig = hex::encode(&self.key.sign(hash.as_bytes()).to_bytes());
        let entry = Entry {
            seq: self.next,
            ts_ms,
            actor,
            action,
            target,
            prev: self.last.clone(),
            hash: hash.clone(),
            sig,
        };
        self.last = hash;
        self.next = self.next.saturating_add(1);
        entry
    }

    #[must_use]
    pub fn verifying_key(&self) -> ed25519_dalek::VerifyingKey {
        self.key.verifying_key()
    }
}
