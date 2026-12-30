use serde::{Deserialize, Serialize};

use crate::catalog::{BASE_FLASH_KB, BASE_RAM_KB, find};
use crate::error::{FirmwareError, FirmwareResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Board {
    Esp32,
    Esp32S3,
    Esp32C3,
}

impl Board {
    #[must_use]
    pub const fn ram_kb(self) -> u32 {
        match self {
            Self::Esp32 => 320,
            Self::Esp32S3 => 512,
            Self::Esp32C3 => 400,
        }
    }

    #[must_use]
    pub const fn flash_kb(self) -> u32 {
        match self {
            Self::Esp32 | Self::Esp32C3 => 1536,
            Self::Esp32S3 => 3072,
        }
    }

    #[must_use]
    pub const fn target(self) -> &'static str {
        match self {
            Self::Esp32 => "xtensa-esp32-espidf",
            Self::Esp32S3 => "xtensa-esp32s3-espidf",
            Self::Esp32C3 => "riscv32imc-esp-espidf",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FirmwareProfile {
    pub board: Board,
    pub modules: Vec<String>,
    #[serde(default = "yes")]
    pub production: bool,
}

const fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct Hardening {
    pub secure_boot: bool,
    pub flash_encryption: bool,
    pub debug_disabled: bool,
    pub signed_ota: bool,
    pub dual_partition: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuildPlan {
    pub target: &'static str,
    pub features: Vec<String>,
    pub scopes: Vec<&'static str>,
    pub ram_kb: u32,
    pub flash_kb: u32,
    pub draw_ua: u32,
    pub hardening: Hardening,
}

pub fn plan(profile: &FirmwareProfile) -> FirmwareResult<BuildPlan> {
    let mut features: Vec<String> = profile.modules.clone();
    features.sort_unstable();
    if features.windows(2).any(|pair| pair.first() == pair.get(1)) {
        return Err(FirmwareError::DuplicateModule);
    }
    let mut ram = BASE_RAM_KB;
    let mut flash = BASE_FLASH_KB;
    let mut draw: u32 = 0;
    let mut scopes: Vec<&'static str> = vec!["telemetry.report"];
    for name in &features {
        let module = find(name)?;
        ram = ram.saturating_add(module.ram_kb);
        flash = flash.saturating_add(module.flash_kb);
        draw = draw.saturating_add(module.draw_ua);
        scopes.push(module.scope);
    }
    scopes.sort_unstable();
    scopes.dedup();
    if ram > profile.board.ram_kb() {
        return Err(FirmwareError::RamBudget);
    }
    if flash.saturating_mul(2) > profile.board.flash_kb() {
        return Err(FirmwareError::FlashBudget);
    }
    Ok(BuildPlan {
        target: profile.board.target(),
        features,
        scopes,
        ram_kb: ram,
        flash_kb: flash,
        draw_ua: draw,
        hardening: Hardening {
            secure_boot: profile.production,
            flash_encryption: profile.production,
            debug_disabled: profile.production,
            signed_ota: true,
            dual_partition: true,
        },
    })
}
