use crate::error::{FirmwareError, FirmwareResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Module {
    pub name: &'static str,
    pub ram_kb: u32,
    pub flash_kb: u32,
    pub draw_ua: u32,
    pub scope: &'static str,
}

pub const BASE_RAM_KB: u32 = 128;
pub const BASE_FLASH_KB: u32 = 640;

pub const MODULES: &[Module] = &[
    Module {
        name: "wake_word",
        ram_kb: 64,
        flash_kb: 320,
        draw_ua: 18_000,
        scope: "audio.capture",
    },
    Module {
        name: "opus_stream",
        ram_kb: 48,
        flash_kb: 180,
        draw_ua: 12_000,
        scope: "audio.capture",
    },
    Module {
        name: "speaker_out",
        ram_kb: 24,
        flash_kb: 60,
        draw_ua: 20_000,
        scope: "audio.play",
    },
    Module {
        name: "env_sensor",
        ram_kb: 6,
        flash_kb: 24,
        draw_ua: 600,
        scope: "sensor.read",
    },
    Module {
        name: "presence_radar",
        ram_kb: 10,
        flash_kb: 40,
        draw_ua: 9_000,
        scope: "sensor.read",
    },
    Module {
        name: "relay_out",
        ram_kb: 4,
        flash_kb: 16,
        draw_ua: 300,
        scope: "actuator.switch",
    },
    Module {
        name: "led_strip",
        ram_kb: 12,
        flash_kb: 32,
        draw_ua: 40_000,
        scope: "actuator.light",
    },
    Module {
        name: "small_display",
        ram_kb: 36,
        flash_kb: 120,
        draw_ua: 15_000,
        scope: "display.render",
    },
];

pub fn find(name: &str) -> FirmwareResult<&'static Module> {
    MODULES
        .iter()
        .find(|module| module.name == name)
        .ok_or(FirmwareError::UnknownModule)
}
