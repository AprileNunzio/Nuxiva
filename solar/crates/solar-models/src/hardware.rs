use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComputeUnit {
    Cpu,
    Gpu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwareProfile {
    pub ram_mb: u32,
    pub gpu_vram_mb: u32,
    pub cpu_threads: u16,
}

impl HardwareProfile {
    #[must_use]
    pub const fn best_unit(self, needs_mb: u32) -> Option<ComputeUnit> {
        if self.gpu_vram_mb >= needs_mb {
            Some(ComputeUnit::Gpu)
        } else if self.ram_mb >= needs_mb.saturating_mul(2) && self.cpu_threads >= 4 {
            Some(ComputeUnit::Cpu)
        } else {
            None
        }
    }
}
