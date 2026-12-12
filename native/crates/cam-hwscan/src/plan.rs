use serde::{Deserialize, Serialize};

use crate::inventory::Inventory;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decoder {
    Hardware,
    Software,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiClass {
    None,
    Light,
    Standard,
    Heavy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub decoder: Decoder,
    pub ai: AiClass,
    pub max_record_streams: u32,
    pub max_live_streams: u32,
    pub storage_free_mb: u64,
    pub warnings: Vec<String>,
}

const MAX_RECORD: u32 = 64;
const MAX_LIVE: u32 = 32;
const LOW_DISK_MB: u64 = 10_240;
const MB_PER_RECORD: u64 = 64;

pub fn plan(inv: &Inventory) -> Plan {
    let hardware = !inv.gpus.is_empty();
    let by_mem = u32::try_from(inv.mem_mb / MB_PER_RECORD).unwrap_or(u32::MAX);
    let by_cpu = inv.cpu_cores.saturating_mul(8);
    let max_record_streams = by_cpu.min(by_mem).clamp(1, MAX_RECORD);
    let live = if hardware {
        inv.cpu_cores.saturating_mul(4)
    } else {
        inv.cpu_cores
    };
    let max_live_streams = live.clamp(1, MAX_LIVE);
    let ai = ai_class(inv, hardware);
    let storage_free_mb = inv
        .disks
        .iter()
        .map(|d| d.free_mb)
        .fold(0u64, u64::saturating_add);
    let mut warnings = Vec::new();
    if inv.disks.is_empty() {
        warnings.push("storage_unknown".to_owned());
    } else if storage_free_mb < LOW_DISK_MB {
        warnings.push("storage_low".to_owned());
    }
    if inv.mem_mb < 2048 {
        warnings.push("memory_low".to_owned());
    }
    Plan {
        decoder: if hardware {
            Decoder::Hardware
        } else {
            Decoder::Software
        },
        ai,
        max_record_streams,
        max_live_streams,
        storage_free_mb,
        warnings,
    }
}

fn ai_class(inv: &Inventory, hardware: bool) -> AiClass {
    match (hardware, inv.mem_mb, inv.cpu_cores) {
        (true, mem, _) if mem >= 8192 => AiClass::Heavy,
        (_, mem, cores) if mem >= 4096 && cores >= 8 => AiClass::Standard,
        (_, mem, cores) if mem >= 2048 && cores >= 4 => AiClass::Light,
        _ => AiClass::None,
    }
}
