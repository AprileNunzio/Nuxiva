use std::collections::BTreeMap;

use serde::Serialize;

const MAX_EVENTS: usize = 64;

#[derive(Debug, Default, Serialize, Clone)]
pub struct Metrics {
    pub requests: u64,
    pub status_2xx: u64,
    pub status_3xx: u64,
    pub status_4xx: u64,
    pub status_5xx: u64,
    pub latency_total_us: u64,
    pub latency_max_us: u64,
    pub events: BTreeMap<String, u64>,
}

impl Metrics {
    pub fn observe(&mut self, status: u16, micros: u64) {
        self.requests = self.requests.saturating_add(1);
        let bucket = match status {
            200..=299 => &mut self.status_2xx,
            300..=399 => &mut self.status_3xx,
            400..=499 => &mut self.status_4xx,
            _ => &mut self.status_5xx,
        };
        *bucket = bucket.saturating_add(1);
        self.latency_total_us = self.latency_total_us.saturating_add(micros);
        self.latency_max_us = self.latency_max_us.max(micros);
    }

    pub fn event(&mut self, name: &str) {
        if self.events.len() >= MAX_EVENTS && !self.events.contains_key(name) {
            return;
        }
        let slot = self.events.entry(name.to_owned()).or_insert(0);
        *slot = slot.saturating_add(1);
    }
}
