use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::Serialize;

use crate::entry::{Entry, GENESIS};
use crate::hex;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Verdict {
    pub ok: bool,
    pub count: u64,
    pub broken_at: Option<u64>,
}

fn signature_ok(entry: &Entry, key: &VerifyingKey) -> bool {
    hex::decode(&entry.sig)
        .and_then(|raw| <[u8; 64]>::try_from(raw).ok())
        .is_some_and(|raw| {
            key.verify(entry.hash.as_bytes(), &Signature::from_bytes(&raw))
                .is_ok()
        })
}

#[must_use]
pub fn verify(entries: &[Entry], key: &VerifyingKey) -> Verdict {
    let mut prev = GENESIS.to_owned();
    for (index, entry) in entries.iter().enumerate() {
        let expected_seq = u64::try_from(index).unwrap_or(u64::MAX);
        let good = entry.seq == expected_seq
            && entry.prev == prev
            && entry.hash == entry.recomputed()
            && signature_ok(entry, key);
        if !good {
            return Verdict {
                ok: false,
                count: u64::try_from(entries.len()).unwrap_or(u64::MAX),
                broken_at: Some(entry.seq),
            };
        }
        prev.clone_from(&entry.hash);
    }
    Verdict {
        ok: true,
        count: u64::try_from(entries.len()).unwrap_or(u64::MAX),
        broken_at: None,
    }
}
