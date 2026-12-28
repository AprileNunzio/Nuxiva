use serde::{Deserialize, Serialize};

use crate::error::{CalibrateError, CalibrateResult};

const MAX_CORES: u32 = 1024;
const MAX_RATE: u32 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GpuProbe {
    pub infer_per_s: u32,
    pub decode_streams: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HardwareSheet {
    pub cpu_cores: u32,
    pub mem_mb: u64,
    pub cpu_infer_per_s: u32,
    pub gpu: Option<GpuProbe>,
    pub disk_write_mbps: u32,
    pub disk_free_mb: u64,
    pub on_battery: bool,
}

impl HardwareSheet {
    pub fn validate(&self) -> CalibrateResult<()> {
        let gpu_ok = self
            .gpu
            .is_none_or(|g| g.infer_per_s <= MAX_RATE && g.decode_streams <= MAX_RATE);
        if self.cpu_cores == 0
            || self.cpu_cores > MAX_CORES
            || self.cpu_infer_per_s > MAX_RATE
            || !gpu_ok
        {
            return Err(CalibrateError::InvalidSheet);
        }
        Ok(())
    }
}
