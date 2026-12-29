use std::collections::BTreeMap;

use solar_node::{NodeId, TaskKind};

const MAX_ENTRIES: usize = 8192;

#[derive(Debug, Default, Clone)]
pub struct Estimator {
    durations: BTreeMap<(NodeId, TaskKind), u32>,
}

impl Estimator {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn observe(&mut self, node: NodeId, kind: TaskKind, duration_ms: u32) {
        if !self.durations.contains_key(&(node, kind)) && self.durations.len() >= MAX_ENTRIES {
            return;
        }
        let entry = self.durations.entry((node, kind)).or_insert(duration_ms);
        let blended = u64::from(*entry)
            .saturating_mul(7)
            .saturating_add(u64::from(duration_ms))
            / 8;
        *entry = u32::try_from(blended).unwrap_or(u32::MAX);
    }

    #[must_use]
    pub fn expected_ms(&self, node: NodeId, kind: TaskKind) -> Option<u32> {
        self.durations.get(&(node, kind)).copied()
    }
}
