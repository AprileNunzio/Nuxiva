use crate::measure::{MeasureKey, MeasurementReport};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    L0,
    L1,
    L2,
    L3,
    L4,
}

impl Level {
    #[must_use]
    pub const fn rank(self) -> u32 {
        self as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Domain {
    Audio,
    Vision,
    Language,
}

#[must_use]
pub fn level_for(report: &MeasurementReport, domain: Domain) -> Level {
    let cpu = report.floor(MeasureKey::CpuScore).unwrap_or(0);
    let gpu = report.floor(MeasureKey::GpuScore).unwrap_or(0);
    let vram = report.floor(MeasureKey::GpuVramMib).unwrap_or(0);
    let mem = report.floor(MeasureKey::FreeMemMib).unwrap_or(0);
    let tps = report.floor(MeasureKey::TokensPerSecond).unwrap_or(0);
    let big_gpu = gpu >= 60 && vram >= 6_000;
    let mid_gpu = gpu >= 25 && vram >= 2_000;
    match domain {
        Domain::Language => {
            if big_gpu && tps >= 20 {
                Level::L4
            } else if mid_gpu || (cpu >= 60 && mem >= 8_000 && tps >= 5) {
                Level::L3
            } else if cpu >= 20 && mem >= 1_000 {
                Level::L2
            } else if cpu >= 5 {
                Level::L1
            } else {
                Level::L0
            }
        }
        Domain::Vision => {
            if big_gpu {
                Level::L4
            } else if mid_gpu {
                Level::L3
            } else if cpu >= 30 && mem >= 1_000 {
                Level::L2
            } else if cpu >= 5 {
                Level::L1
            } else {
                Level::L0
            }
        }
        Domain::Audio => {
            if big_gpu || (mid_gpu && cpu >= 40) {
                Level::L4
            } else if mid_gpu || cpu >= 50 {
                Level::L3
            } else if cpu >= 15 && mem >= 256 {
                Level::L2
            } else if cpu >= 3 {
                Level::L1
            } else {
                Level::L0
            }
        }
    }
}
