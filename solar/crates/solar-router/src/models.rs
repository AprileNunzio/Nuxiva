use std::collections::BTreeMap;

use solar_domain::{SolarError, SolarResult};
use solar_node::{DataClass, NodeId};

use crate::measure::MeasureKey;
use crate::view::NodeView;

const MAX_MODELS: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelEntry {
    pub id: String,
    pub local: bool,
    pub memory_mib: u32,
    pub context: u32,
    pub vision: bool,
    pub tools: bool,
    pub languages: Vec<String>,
    pub quality: u8,
    pub cost_milli: u32,
}

#[derive(Debug, Clone)]
pub struct ModelNeeds {
    pub vision: bool,
    pub tools: bool,
    pub language: String,
    pub min_context: u32,
    pub allow_remote: bool,
    pub data: DataClass,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelChoice {
    pub model: String,
    pub score: u32,
}

#[derive(Debug, Default)]
pub struct ModelRegistry {
    entries: Vec<ModelEntry>,
    speed: BTreeMap<(NodeId, String), u32>,
}

impl ModelRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, entry: ModelEntry) -> SolarResult<()> {
        if entry.id.is_empty() || entry.id.len() > 64 || entry.quality > 100 {
            return Err(SolarError::invalid("solar.error.router.model"));
        }
        if self.entries.iter().any(|e| e.id == entry.id) {
            return Err(SolarError::conflict("solar.error.router.model_duplicate"));
        }
        if self.entries.len() >= MAX_MODELS {
            return Err(SolarError::limit("solar.error.router.model_full"));
        }
        self.entries.push(entry);
        Ok(())
    }

    pub fn record_speed(&mut self, node: NodeId, model: &str, tokens_per_second: u32) {
        self.speed
            .insert((node, model.to_owned()), tokens_per_second);
    }

    fn capacity(host: &NodeView) -> u32 {
        let vram = host.report.floor(MeasureKey::GpuVramMib).unwrap_or(0);
        if vram > 0 { vram } else { host.free_mem_mib() }
    }

    #[must_use]
    pub fn choose(&self, needs: &ModelNeeds, host: &NodeView) -> Vec<ModelChoice> {
        let restricted = matches!(needs.data, DataClass::Minor | DataClass::Confidential);
        let capacity = Self::capacity(host);
        let mut out: Vec<ModelChoice> = self
            .entries
            .iter()
            .filter(|m| m.local || (needs.allow_remote && !restricted))
            .filter(|m| !m.local || m.memory_mib <= capacity)
            .filter(|m| m.context >= needs.min_context)
            .filter(|m| !needs.vision || m.vision)
            .filter(|m| !needs.tools || m.tools)
            .filter(|m| m.languages.contains(&needs.language))
            .map(|m| {
                let tps = self
                    .speed
                    .get(&(host.id, m.id.clone()))
                    .copied()
                    .unwrap_or(0);
                let score = u32::from(m.quality)
                    .saturating_mul(10)
                    .saturating_add(tps.min(100))
                    .saturating_sub(m.cost_milli.min(50));
                ModelChoice {
                    model: m.id.clone(),
                    score,
                }
            })
            .collect();
        out.sort_by(|a, b| b.score.cmp(&a.score).then(a.model.cmp(&b.model)));
        out
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SpendLimit {
    limit_milli: u64,
    spent_milli: u64,
}

impl SpendLimit {
    #[must_use]
    pub const fn new(limit_milli: u64) -> Self {
        Self {
            limit_milli,
            spent_milli: 0,
        }
    }

    pub fn charge(&mut self, cost_milli: u64) -> SolarResult<()> {
        let next = self.spent_milli.saturating_add(cost_milli);
        if next > self.limit_milli {
            return Err(SolarError::limit("solar.error.router.budget"));
        }
        self.spent_milli = next;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.spent_milli = 0;
    }
}
