use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use nuxiva_nvr_event::{Event, Notice};
use nuxiva_nvr_search::{Indexed, Query, search};
use nuxiva_nvr_store::{Journal, KeyRing, Record};
use serde::{Deserialize, Serialize};

use crate::error::{ArgoError, ArgoResult};

const MAX_JOURNAL: u64 = 256 * 1024 * 1024;
const MAX_LIMIT: usize = 200;

pub fn load_journal(path: &Path) -> ArgoResult<Journal> {
    let mut journal = Journal::new();
    let Ok(meta) = fs::metadata(path) else {
        return Ok(journal);
    };
    if meta.len() > MAX_JOURNAL {
        return Err(ArgoError::Io);
    }
    let text = fs::read_to_string(path).map_err(|_| ArgoError::Io)?;
    for line in text.lines().filter(|l| !l.is_empty()) {
        let record: Record = serde_json::from_str(line).map_err(|_| ArgoError::Crypto)?;
        journal.restore(record).map_err(|_| ArgoError::Crypto)?;
    }
    journal.verify().map_err(|_| ArgoError::Crypto)?;
    Ok(journal)
}

#[must_use]
pub fn events(journal: &Journal, ring: &KeyRing) -> Vec<Event> {
    let mut latest: BTreeMap<String, Event> = BTreeMap::new();
    for seq in 0..u64::try_from(journal.len()).unwrap_or(0) {
        let Ok(plain) = journal.read(ring, seq) else {
            continue;
        };
        if let Ok(notice) = serde_json::from_slice::<Notice>(&plain) {
            latest.insert(notice.event.id.clone(), notice.event);
        }
    }
    let mut all: Vec<Event> = latest.into_values().collect();
    all.sort_by(|a, b| b.start_ms.cmp(&a.start_ms).then_with(|| a.id.cmp(&b.id)));
    all
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchRequest {
    pub text: String,
    pub now_ms: u64,
    pub offset_min: i64,
    pub limit: usize,
}

#[derive(Debug, Serialize)]
pub struct Hit {
    pub event: Event,
    pub score: i32,
}

#[must_use]
pub fn run_search(all: &[Event], request: &SearchRequest) -> Vec<Hit> {
    let query: Query = nuxiva_nvr_search::parse(&request.text, request.now_ms, request.offset_min);
    let items: Vec<Indexed> = all
        .iter()
        .map(|e| Indexed {
            id: e.id.clone(),
            label: e.label.clone(),
            start_ms: e.start_ms,
            text: format!("{} {}", e.camera, e.label),
            embedding: None,
        })
        .collect();
    let limit = request.limit.clamp(1, MAX_LIMIT);
    search(&items, &query, None, 0, limit)
        .into_iter()
        .filter_map(|(id, score)| {
            all.iter()
                .find(|e| e.id == id)
                .cloned()
                .map(|event| Hit { event, score })
        })
        .collect()
}
