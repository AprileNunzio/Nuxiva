use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io;
use std::net::IpAddr;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

const RECENT: usize = 300;
const TRACKED: usize = 5000;
const TOP: usize = 20;

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub at: u64,
    pub client: String,
    pub name: String,
    pub qtype: u16,
    pub action: String,
}

#[derive(Debug, Default)]
struct Inner {
    total: u64,
    blocked: u64,
    cached: u64,
    forwarded: u64,
    failed: u64,
    limited: u64,
    dropped: u64,
    rebinding: u64,
    categories: HashMap<&'static str, u64>,
    domains: HashMap<String, u64>,
    clients: HashMap<IpAddr, u64>,
    recent: VecDeque<Entry>,
}

#[derive(Debug, Default)]
pub struct Stats {
    inner: Mutex<Inner>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Forwarded,
    Cached,
    Blocked(&'static str),
    CnameBlocked(&'static str),
    Rebinding,
    Failed,
    Limited,
    Dropped,
}

fn bump(value: &mut u64) {
    *value = value.saturating_add(1);
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Outcome {
    fn label(self) -> String {
        match self {
            Self::Forwarded => "allowed".to_owned(),
            Self::Cached => "cached".to_owned(),
            Self::Blocked(c) => format!("blocked:{c}"),
            Self::CnameBlocked(c) => format!("cname:{c}"),
            Self::Rebinding => "rebinding".to_owned(),
            Self::Failed => "failed".to_owned(),
            Self::Limited => "limited".to_owned(),
            Self::Dropped => "dropped".to_owned(),
        }
    }
}

impl Stats {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    pub fn record(
        &self,
        client: IpAddr,
        name: &str,
        qtype: u16,
        outcome: Outcome,
        keep_names: bool,
    ) {
        let mut inner = self.lock();
        bump(&mut inner.total);
        match outcome {
            Outcome::Forwarded => bump(&mut inner.forwarded),
            Outcome::Cached => bump(&mut inner.cached),
            Outcome::Blocked(category) | Outcome::CnameBlocked(category) => {
                bump(&mut inner.blocked);
                bump(inner.categories.entry(category).or_insert(0));
                if keep_names && (inner.domains.len() < TRACKED || inner.domains.contains_key(name))
                {
                    bump(inner.domains.entry(name.to_owned()).or_insert(0));
                }
            }
            Outcome::Rebinding => bump(&mut inner.rebinding),
            Outcome::Failed => bump(&mut inner.failed),
            Outcome::Limited => bump(&mut inner.limited),
            Outcome::Dropped => bump(&mut inner.dropped),
        }
        if inner.clients.len() < TRACKED || inner.clients.contains_key(&client) {
            bump(inner.clients.entry(client).or_insert(0));
        }
        if keep_names {
            if inner.recent.len() >= RECENT {
                inner.recent.pop_front();
            }
            inner.recent.push_back(Entry {
                at: now(),
                client: client.to_string(),
                name: name.to_owned(),
                qtype,
                action: outcome.label(),
            });
        }
    }

    pub fn reset(&self) {
        *self.lock() = Inner::default();
    }

    #[must_use]
    pub fn snapshot(&self, listed: usize, cache: usize) -> serde_json::Value {
        let inner = self.lock();
        let mut domains: Vec<_> = inner.domains.iter().collect();
        domains.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        let mut clients: Vec<_> = inner.clients.iter().collect();
        clients.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        let categories: HashMap<_, _> = inner.categories.iter().collect();
        serde_json::json!({
            "updated": now(),
            "total": inner.total,
            "blocked": inner.blocked,
            "cached": inner.cached,
            "forwarded": inner.forwarded,
            "failed": inner.failed,
            "limited": inner.limited,
            "dropped": inner.dropped,
            "rebinding": inner.rebinding,
            "listed_domains": listed,
            "cache_entries": cache,
            "categories": categories,
            "top_blocked": domains.iter().take(TOP).map(|(n, c)| serde_json::json!({"name": n, "count": c})).collect::<Vec<_>>(),
            "top_clients": clients.iter().take(TOP).map(|(n, c)| serde_json::json!({"client": n.to_string(), "count": c})).collect::<Vec<_>>(),
            "recent": inner.recent.iter().rev().cloned().collect::<Vec<_>>(),
        })
    }

    pub fn write(&self, dir: &Path, listed: usize, cache: usize) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let temporary = dir.join("stats.json.tmp");
        let body = serde_json::to_vec(&self.snapshot(listed, cache))?;
        fs::write(&temporary, body)?;
        fs::rename(&temporary, dir.join("stats.json"))
    }
}
