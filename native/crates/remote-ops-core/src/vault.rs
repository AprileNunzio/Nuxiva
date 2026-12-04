use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::check;
use crate::error::{RemoteError, RemoteResult};
use crate::seal::{Sealed, Sealer};

pub const MAX_ENTRIES: usize = 256;
pub const MAX_SECRET_BYTES: usize = 16 * 1024;
pub const MIN_TTL_MS: u64 = 1_000;
pub const MAX_TTL_MS: u64 = 30 * 24 * 3_600_000;
pub const MAX_USES: u32 = 10_000;
const SNAPSHOT_AAD: &[u8] = b"nuxiva.remote-ops.vault.snapshot.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Password,
    PrivateKey,
    Token,
}

impl Kind {
    pub fn parse(raw: &str) -> RemoteResult<Self> {
        match raw {
            "password" => Ok(Self::Password),
            "private_key" => Ok(Self::PrivateKey),
            "token" => Ok(Self::Token),
            _ => Err(RemoteError::Invalid("remote.invalid.kind")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Active,
    Expired,
    Exhausted,
    Revoked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meta {
    pub id: String,
    pub kind: Kind,
    pub host: String,
    pub user: String,
    pub created_ms: u64,
    pub expires_ms: u64,
    pub max_uses: u32,
    pub uses: u32,
    pub revoked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct View {
    pub id: String,
    pub kind: Kind,
    pub host: String,
    pub user: String,
    pub expires_ms: u64,
    pub remaining_uses: u32,
    pub status: Status,
}

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    meta: Meta,
    sealed: Sealed,
}

pub struct Lease {
    pub id: String,
    pub kind: Kind,
    secret: Zeroizing<Vec<u8>>,
}

impl std::fmt::Debug for Lease {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lease")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl Lease {
    #[must_use]
    pub fn secret(&self) -> &[u8] {
        self.secret.as_slice()
    }
}

pub struct Vault {
    sealer: Sealer,
    entries: BTreeMap<String, Entry>,
}

impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vault")
            .field("entries", &self.entries.len())
            .finish_non_exhaustive()
    }
}

fn aad(id: &str, host: &str, user: &str) -> Vec<u8> {
    format!("nuxiva.remote-ops.secret.v1\n{id}\n{host}\n{user}").into_bytes()
}

fn status(meta: &Meta, now_ms: u64) -> Status {
    if meta.revoked {
        Status::Revoked
    } else if now_ms >= meta.expires_ms {
        Status::Expired
    } else if meta.uses >= meta.max_uses {
        Status::Exhausted
    } else {
        Status::Active
    }
}

#[derive(Debug)]
pub struct Request<'a> {
    pub id: &'a str,
    pub kind: Kind,
    pub host: &'a str,
    pub user: &'a str,
    pub secret: &'a [u8],
    pub ttl_ms: u64,
    pub max_uses: u32,
}

impl Vault {
    #[must_use]
    pub const fn new(sealer: Sealer) -> Self {
        Self {
            sealer,
            entries: BTreeMap::new(),
        }
    }

    pub fn store(&mut self, request: &Request<'_>, now_ms: u64) -> RemoteResult<()> {
        let id = check::id(request.id)?;
        let host = check::host(request.host)?;
        let user = check::user(request.user)?;
        if request.secret.is_empty() || request.secret.len() > MAX_SECRET_BYTES {
            return Err(RemoteError::Invalid("remote.invalid.secret"));
        }
        if !(MIN_TTL_MS..=MAX_TTL_MS).contains(&request.ttl_ms) {
            return Err(RemoteError::Invalid("remote.invalid.ttl"));
        }
        if request.max_uses == 0 || request.max_uses > MAX_USES {
            return Err(RemoteError::Invalid("remote.invalid.uses"));
        }
        if !self.entries.contains_key(&id) && self.entries.len() >= MAX_ENTRIES {
            return Err(RemoteError::Full);
        }
        let sealed = self.sealer.seal(request.secret, &aad(&id, &host, &user))?;
        let meta = Meta {
            id: id.clone(),
            kind: request.kind,
            host,
            user,
            created_ms: now_ms,
            expires_ms: now_ms.saturating_add(request.ttl_ms),
            max_uses: request.max_uses,
            uses: 0,
            revoked: false,
        };
        self.entries.insert(id, Entry { meta, sealed });
        Ok(())
    }

    pub fn lease(&mut self, id: &str, host: &str, user: &str, now_ms: u64) -> RemoteResult<Lease> {
        let host = check::host(host)?;
        let entry = self.entries.get_mut(id).ok_or(RemoteError::Unknown)?;
        match status(&entry.meta, now_ms) {
            Status::Revoked => return Err(RemoteError::Revoked),
            Status::Expired => return Err(RemoteError::Expired),
            Status::Exhausted => return Err(RemoteError::Exhausted),
            Status::Active => {}
        }
        if entry.meta.host != host || entry.meta.user != user {
            return Err(RemoteError::HostMismatch);
        }
        let secret = self
            .sealer
            .open(&entry.sealed, &aad(id, &entry.meta.host, &entry.meta.user))?;
        entry.meta.uses = entry.meta.uses.saturating_add(1);
        Ok(Lease {
            id: entry.meta.id.clone(),
            kind: entry.meta.kind,
            secret,
        })
    }

    pub fn revoke(&mut self, id: &str) -> RemoteResult<()> {
        let entry = self.entries.get_mut(id).ok_or(RemoteError::Unknown)?;
        entry.meta.revoked = true;
        Ok(())
    }

    pub fn revoke_all(&mut self) -> usize {
        self.entries.values_mut().fold(0, |count, entry| {
            let fresh = !entry.meta.revoked;
            entry.meta.revoked = true;
            count.saturating_add(usize::from(fresh))
        })
    }

    pub fn purge(&mut self, now_ms: u64) -> usize {
        let before = self.entries.len();
        self.entries
            .retain(|_, entry| status(&entry.meta, now_ms) == Status::Active);
        before.saturating_sub(self.entries.len())
    }

    pub fn erase(&mut self, id: &str) -> RemoteResult<()> {
        self.entries
            .remove(id)
            .map(|_| ())
            .ok_or(RemoteError::Unknown)
    }

    #[must_use]
    pub fn list(&self, now_ms: u64) -> Vec<View> {
        self.entries
            .values()
            .map(|entry| View {
                id: entry.meta.id.clone(),
                kind: entry.meta.kind,
                host: entry.meta.host.clone(),
                user: entry.meta.user.clone(),
                expires_ms: entry.meta.expires_ms,
                remaining_uses: entry.meta.max_uses.saturating_sub(entry.meta.uses),
                status: status(&entry.meta, now_ms),
            })
            .collect()
    }

    pub fn snapshot(&self) -> RemoteResult<Vec<u8>> {
        let rows: Vec<&Entry> = self.entries.values().collect();
        let plain = Zeroizing::new(serde_json::to_vec(&rows).map_err(|_| RemoteError::Seal)?);
        let sealed = self.sealer.seal(plain.as_slice(), SNAPSHOT_AAD)?;
        serde_json::to_vec(&sealed).map_err(|_| RemoteError::Seal)
    }

    pub fn restore(sealer: Sealer, bytes: &[u8]) -> RemoteResult<Self> {
        let sealed: Sealed = serde_json::from_slice(bytes).map_err(|_| RemoteError::Tampered)?;
        let plain = sealer.open(&sealed, SNAPSHOT_AAD)?;
        let rows: Vec<Entry> =
            serde_json::from_slice(plain.as_slice()).map_err(|_| RemoteError::Tampered)?;
        if rows.len() > MAX_ENTRIES {
            return Err(RemoteError::Tampered);
        }
        let mut entries = BTreeMap::new();
        for row in rows {
            check::id(&row.meta.id).map_err(|_| RemoteError::Tampered)?;
            entries.insert(row.meta.id.clone(), row);
        }
        Ok(Self { sealer, entries })
    }
}
