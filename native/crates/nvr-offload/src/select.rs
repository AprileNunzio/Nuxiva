use crate::breaker::Breaker;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub id: String,
    pub authenticated: bool,
    pub accepts_masked_only: bool,
    pub latency_ms: u32,
    pub breaker: Breaker,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Remote(String),
    Local,
    None,
}

#[must_use]
pub fn select(
    nodes: &[Node],
    frames_masked: bool,
    max_latency_ms: u32,
    local_available: bool,
    now_ms: u64,
) -> Target {
    let best = nodes
        .iter()
        .filter(|n| n.authenticated && n.accepts_masked_only && frames_masked)
        .filter(|n| n.latency_ms <= max_latency_ms && n.breaker.available(now_ms))
        .min_by(|a, b| (a.latency_ms, &a.id).cmp(&(b.latency_ms, &b.id)));
    match best {
        Some(n) => Target::Remote(n.id.clone()),
        None if local_available => Target::Local,
        None => Target::None,
    }
}
