use std::collections::BTreeSet;

use solar_node::{CapabilityId, NodeId, Power};
use solar_registry::NodeRecord;

use crate::measure::{MeasureKey, MeasurementReport};

#[derive(Debug, Clone)]
pub struct NodeView {
    pub id: NodeId,
    pub serving: bool,
    pub approved: BTreeSet<CapabilityId>,
    pub report: MeasurementReport,
    pub zone: Option<String>,
    pub power: Power,
    pub remote: bool,
    pub reliability: u8,
}

impl NodeView {
    #[must_use]
    pub fn from_record(
        id: NodeId,
        record: &NodeRecord,
        report: MeasurementReport,
        zone: Option<String>,
        remote: bool,
    ) -> Self {
        Self {
            id,
            serving: record.state.serves_tasks(),
            approved: record.approved.clone(),
            power: record.manifest.body.resources.power,
            report,
            zone,
            remote,
            reliability: 100,
        }
    }

    #[must_use]
    pub fn load_permille(&self) -> u32 {
        self.report
            .value(MeasureKey::LoadPermille)
            .unwrap_or(0)
            .min(1000)
    }

    #[must_use]
    pub fn latency_ms(&self) -> u32 {
        self.report.value(MeasureKey::LatencyMs).unwrap_or(u32::MAX)
    }

    #[must_use]
    pub fn free_mem_mib(&self) -> u32 {
        self.report.floor(MeasureKey::FreeMemMib).unwrap_or(0)
    }

    #[must_use]
    pub fn temp_c(&self) -> u32 {
        self.report.value(MeasureKey::TempC).unwrap_or(40)
    }

    #[must_use]
    pub fn battery_pct(&self) -> Option<u32> {
        self.report.value(MeasureKey::BatteryPct)
    }
}
