use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{StoreError, StoreResult};
use crate::keyring::{KeyRing, valid_day};

pub const MAX_PAYLOAD: usize = 262_144;
const GENESIS: [u8; 32] = [0; 32];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub seq: u64,
    pub ts_ms: u64,
    pub day: String,
    pub prev: [u8; 32],
    pub nonce: [u8; 24],
    pub cipher: Vec<u8>,
}

impl Record {
    fn aad(&self) -> Vec<u8> {
        let mut aad = Vec::with_capacity(64);
        aad.extend_from_slice(b"nuxiva.nvr.journal.v1");
        aad.extend_from_slice(&self.seq.to_be_bytes());
        aad.extend_from_slice(&self.ts_ms.to_be_bytes());
        aad.extend_from_slice(self.day.as_bytes());
        aad.extend_from_slice(&self.prev);
        aad
    }

    #[must_use]
    pub fn hash(&self) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(self.aad());
        h.update(self.nonce);
        h.update(&self.cipher);
        h.finalize().into()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Journal {
    records: Vec<Record>,
}

impl Journal {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.records.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    #[must_use]
    pub fn head(&self) -> [u8; 32] {
        self.records.last().map_or(GENESIS, Record::hash)
    }

    pub fn append(
        &mut self,
        ring: &KeyRing,
        day: &str,
        ts_ms: u64,
        payload: &[u8],
        nonce: [u8; 24],
    ) -> StoreResult<u64> {
        if !valid_day(day) {
            return Err(StoreError::Day);
        }
        if payload.len() > MAX_PAYLOAD {
            return Err(StoreError::TooLarge);
        }
        let mut record = Record {
            seq: u64::try_from(self.records.len()).unwrap_or(u64::MAX),
            ts_ms,
            day: day.to_owned(),
            prev: self.head(),
            nonce,
            cipher: Vec::new(),
        };
        let cipher =
            XChaCha20Poly1305::new_from_slice(ring.key(day)?).map_err(|_| StoreError::Crypto)?;
        record.cipher = cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: payload,
                    aad: &record.aad(),
                },
            )
            .map_err(|_| StoreError::Crypto)?;
        let seq = record.seq;
        self.records.push(record);
        Ok(seq)
    }

    pub fn verify(&self) -> StoreResult<()> {
        let mut prev = GENESIS;
        for (i, r) in self.records.iter().enumerate() {
            if r.prev != prev || r.seq != u64::try_from(i).unwrap_or(u64::MAX) {
                return Err(StoreError::Chain);
            }
            prev = r.hash();
        }
        Ok(())
    }

    pub fn read(&self, ring: &KeyRing, seq: u64) -> StoreResult<Vec<u8>> {
        let index = usize::try_from(seq).map_err(|_| StoreError::Chain)?;
        let r = self.records.get(index).ok_or(StoreError::Chain)?;
        let cipher =
            XChaCha20Poly1305::new_from_slice(ring.key(&r.day)?).map_err(|_| StoreError::Crypto)?;
        cipher
            .decrypt(
                XNonce::from_slice(&r.nonce),
                Payload {
                    msg: &r.cipher,
                    aad: &r.aad(),
                },
            )
            .map_err(|_| StoreError::Crypto)
    }

    pub fn restore(&mut self, record: Record) -> StoreResult<()> {
        if record.seq != u64::try_from(self.records.len()).unwrap_or(u64::MAX)
            || record.prev != self.head()
        {
            return Err(StoreError::Chain);
        }
        self.records.push(record);
        Ok(())
    }

    #[must_use]
    pub fn last(&self) -> Option<&Record> {
        self.records.last()
    }

    pub fn tamper_for_test(&mut self, index: usize) {
        if let Some(r) = self.records.get_mut(index) {
            if let Some(b) = r.cipher.first_mut() {
                *b ^= 1;
            }
        }
    }
}
