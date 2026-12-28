use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelRule {
    pub label: String,
    pub keep_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventRef {
    pub id: String,
    pub label: String,
    pub end_ms: u64,
    pub pinned: bool,
}

#[must_use]
pub fn expired_events(
    events: &[EventRef],
    rules: &[LabelRule],
    default_ms: u64,
    now_ms: u64,
) -> Vec<String> {
    let by_label: BTreeMap<&str, u64> = rules
        .iter()
        .map(|r| (r.label.as_str(), r.keep_ms))
        .collect();
    events
        .iter()
        .filter(|e| !e.pinned)
        .filter(|e| {
            let keep = by_label
                .get(e.label.as_str())
                .copied()
                .unwrap_or(default_ms);
            now_ms.saturating_sub(e.end_ms) > keep
        })
        .map(|e| e.id.clone())
        .collect()
}
