use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use solar_console::{AdminConsole, Handler};

use crate::metrics::{Metrics, access_line, status_of};

#[derive(Debug, Clone)]
pub struct Shared(pub Arc<Mutex<AdminConsole>>, pub Arc<Metrics>);

impl Handler for Shared {
    fn handle(&mut self, peer: &str, now_ms: u64, head: &[u8]) -> Vec<u8> {
        let started = Instant::now();
        let reply = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .handle(peer, now_ms, head);
        let latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let status = status_of(&reply);
        self.1.observe(status, latency_ms);
        eprintln!("{}", access_line(now_ms, head, status, latency_ms));
        reply
    }
}
