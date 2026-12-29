use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::json;

const BOUNDS_MS: [u64; 6] = [5, 20, 100, 500, 2000, u64::MAX];

#[derive(Debug, Default)]
pub struct Metrics {
    requests: AtomicU64,
    ok: AtomicU64,
    client_errors: AtomicU64,
    server_errors: AtomicU64,
    latency_sum_ms: AtomicU64,
    buckets: [AtomicU64; 6],
    started_ms: AtomicU64,
}

fn bump(counter: &AtomicU64, by: u64) {
    counter.fetch_add(by, Ordering::Relaxed);
}

fn load(counter: &AtomicU64) -> u64 {
    counter.load(Ordering::Relaxed)
}

impl Metrics {
    #[must_use]
    pub fn new(now_ms: u64) -> Self {
        let metrics = Self::default();
        metrics.started_ms.store(now_ms, Ordering::Relaxed);
        metrics
    }

    pub fn observe(&self, status: u16, latency_ms: u64) {
        bump(&self.requests, 1);
        match status {
            0..=399 => bump(&self.ok, 1),
            400..=499 => bump(&self.client_errors, 1),
            _ => bump(&self.server_errors, 1),
        }
        bump(&self.latency_sum_ms, latency_ms);
        if let Some(index) = BOUNDS_MS.iter().position(|bound| latency_ms <= *bound) {
            if let Some(bucket) = self.buckets.get(index) {
                bump(bucket, 1);
            }
        }
    }

    fn percentile_ms(counts: &[u64], total: u64, percent: u64) -> u64 {
        let target = total.saturating_mul(percent).div_ceil(100);
        let mut seen = 0u64;
        for (count, bound) in counts.iter().zip(BOUNDS_MS) {
            seen = seen.saturating_add(*count);
            if seen >= target {
                return bound;
            }
        }
        u64::MAX
    }

    #[must_use]
    pub fn snapshot(&self, now_ms: u64) -> serde_json::Value {
        let counts: Vec<u64> = self.buckets.iter().map(load).collect();
        let total = load(&self.requests);
        let average = load(&self.latency_sum_ms).checked_div(total).unwrap_or(0);
        let p95 = Self::percentile_ms(&counts, total, 95);
        json!({
            "uptime_s": now_ms.saturating_sub(load(&self.started_ms)) / 1000,
            "requests": total,
            "status": {
                "ok": load(&self.ok),
                "client_error": load(&self.client_errors),
                "server_error": load(&self.server_errors),
            },
            "latency_ms": {
                "average": average,
                "p95_bucket": if p95 == u64::MAX { json!("over_2000") } else { json!(p95) },
                "buckets": counts,
                "bounds": [5, 20, 100, 500, 2000],
            },
        })
    }
}

#[must_use]
pub fn status_of(reply: &[u8]) -> u16 {
    reply
        .get(9..12)
        .and_then(|digits| core::str::from_utf8(digits).ok())
        .and_then(|text| text.parse().ok())
        .unwrap_or(0)
}

#[must_use]
pub fn access_line(ts_ms: u64, head: &[u8], status: u16, latency_ms: u64) -> String {
    let line = head.split(|b| *b == b'\r').next().unwrap_or_default();
    let text = String::from_utf8_lossy(line);
    let mut parts = text.split(' ');
    let method: String = parts.next().unwrap_or_default().chars().take(8).collect();
    let path: String = parts
        .next()
        .unwrap_or_default()
        .split('?')
        .next()
        .unwrap_or_default()
        .chars()
        .filter(char::is_ascii_graphic)
        .take(64)
        .collect();
    json!({ "ts": ts_ms, "method": method, "path": path, "status": status, "ms": latency_ms })
        .to_string()
}
