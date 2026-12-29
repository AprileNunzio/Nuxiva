use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};
use solar_domain::{Entropy, SolarResult};
use solar_events::{Event, EventBus, Subscription, Topic};
use solar_memory::{Consolidator, MemoryStore};
use solar_node::{Catalog, NodeId};
use solar_registry::{NodeState, Registry};

use crate::{local_node, sysinfo};

const FEED_CAP: usize = 24;

#[derive(Debug)]
pub struct Live {
    node: NodeId,
    registry: Mutex<Registry>,
    memory: Mutex<(MemoryStore, Consolidator)>,
    bus: EventBus,
    feed: Mutex<(Subscription, VecDeque<Value>)>,
    started_ms: u64,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Live {
    pub fn boot(entropy: &dyn Entropy, now_ms: u64) -> SolarResult<Self> {
        let bus = EventBus::new();
        let subscription = bus.subscribe("solar")?;
        let mut registry = Registry::new(Catalog::builtin()?);
        let (node, manifest) = local_node::manifest(entropy)?;
        registry.discover(manifest, now_ms)?;
        registry.approve(&node, &[], now_ms)?;
        registry.scan_accepted(&node, now_ms)?;
        let live = Self {
            node,
            registry: Mutex::new(registry),
            memory: Mutex::new((MemoryStore::new(), Consolidator::new())),
            bus,
            feed: Mutex::new((subscription, VecDeque::new())),
            started_ms: now_ms,
        };
        live.publish("solar.console.started", json!({}), now_ms)?;
        live.relay_registry()?;
        Ok(live)
    }

    fn publish(&self, topic: &str, payload: Value, at_ms: u64) -> SolarResult<()> {
        self.bus
            .publish(&Event::new(Topic::parse(topic)?, 1, at_ms, payload)?)?;
        Ok(())
    }

    fn relay_registry(&self) -> SolarResult<()> {
        let changes = lock(&self.registry).take_changes();
        for change in changes {
            self.publish(
                &format!("solar.registry.{}", change.to.key()),
                json!({ "node": change.node.to_hex() }),
                change.at_ms,
            )?;
        }
        Ok(())
    }

    fn drain(&self) -> Vec<Value> {
        let mut feed = lock(&self.feed);
        while let Some(event) = feed.0.try_next() {
            if feed.1.len() >= FEED_CAP {
                feed.1.pop_front();
            }
            feed.1.push_back(json!({
                "topic": event.topic().as_str(),
                "at_ms": event.at_ms(),
                "payload": event.payload(),
            }));
        }
        feed.1.iter().rev().cloned().collect()
    }

    pub fn data(&self, now_ms: u64) -> SolarResult<Value> {
        lock(&self.registry).heartbeat(&self.node, now_ms)?;
        self.relay_registry()?;
        let nodes: Vec<Value> = lock(&self.registry)
            .nodes()
            .map(|(id, record)| {
                json!({
                    "id": id.to_hex(),
                    "state": record.state.key(),
                    "serving": record.state == NodeState::Online,
                    "device_class": record.manifest.body.device_class,
                    "last_seen_ms": record.last_seen_ms,
                })
            })
            .collect();
        let (entries, pending) = {
            let memory = lock(&self.memory);
            (memory.0.len(), memory.1.pending().count())
        };
        Ok(json!({
            "now_ms": now_ms,
            "uptime_ms": now_ms.saturating_sub(self.started_ms),
            "system": sysinfo::snapshot(),
            "nodes": nodes,
            "memory": { "entries": entries, "pending": pending },
            "events": self.drain(),
        }))
    }
}
