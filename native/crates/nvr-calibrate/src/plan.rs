use crate::camera::{CameraDecl, validate};
use crate::error::CalibrateResult;
use crate::mode::Mode;
use crate::profile::{CameraPlan, ModelClass, Profile, Provider};
use crate::sheet::HardwareSheet;

const DUTY_PERCENT: u64 = 30;
const MIN_MEM_MB: u64 = 2048;
const HEAVY_GPU_RATE: u32 = 200;
const STANDARD_CPU_RATE: u32 = 40;
const DISK_HEADROOM_PERCENT: u64 = 70;
const BATTERY_PERCENT: u64 = 50;

struct Engine {
    provider: Provider,
    model: ModelClass,
    rate: u64,
}

fn engine(sheet: &HardwareSheet) -> Engine {
    if sheet.mem_mb < MIN_MEM_MB {
        return Engine {
            provider: Provider::None,
            model: ModelClass::Light,
            rate: 0,
        };
    }
    if let Some(gpu) = sheet.gpu.filter(|g| g.infer_per_s > 0) {
        let model = if gpu.infer_per_s >= HEAVY_GPU_RATE {
            ModelClass::Heavy
        } else {
            ModelClass::Standard
        };
        return Engine {
            provider: Provider::Gpu,
            model,
            rate: u64::from(gpu.infer_per_s),
        };
    }
    if sheet.cpu_infer_per_s == 0 {
        return Engine {
            provider: Provider::None,
            model: ModelClass::Light,
            rate: 0,
        };
    }
    let model = if sheet.cpu_infer_per_s >= STANDARD_CPU_RATE {
        ModelClass::Standard
    } else {
        ModelClass::Light
    };
    Engine {
        provider: Provider::Cpu,
        model,
        rate: u64::from(sheet.cpu_infer_per_s),
    }
}

fn demand(fps: u8) -> u64 {
    u64::from(fps).saturating_mul(DUTY_PERCENT)
}

fn record_kb_per_s(cameras: &[CameraDecl]) -> u64 {
    cameras
        .iter()
        .map(|c| u64::from(c.main_kbps))
        .fold(0u64, u64::saturating_add)
        .saturating_div(8)
}

#[must_use]
pub fn safe_profile(cameras: &[CameraDecl], reason: &str) -> Profile {
    Profile {
        plans: cameras
            .iter()
            .map(|c| CameraPlan {
                id: c.id.clone(),
                record: true,
                analysis: false,
                provider: Provider::None,
                model: ModelClass::Light,
                analysis_fps: 0,
                reason: reason.to_owned(),
            })
            .collect(),
        warnings: vec![reason.to_owned()],
        analyzed: 0,
    }
}

pub fn calibrate(
    sheet: &HardwareSheet,
    cameras: &[CameraDecl],
    mode: Mode,
) -> CalibrateResult<Profile> {
    sheet.validate()?;
    validate(cameras)?;
    let eng = engine(sheet);
    if eng.provider == Provider::None {
        return Ok(safe_profile(cameras, "no_ai_capacity"));
    }
    let mut percent = mode.budget_percent();
    let mut warnings = Vec::new();
    if sheet.on_battery {
        percent = percent.min(BATTERY_PERCENT);
        warnings.push("on_battery".to_owned());
    }
    let mut budget = eng.rate.saturating_mul(percent);
    let mut order: Vec<&CameraDecl> = cameras.iter().collect();
    order.sort_by(|a, b| (a.priority, &a.id).cmp(&(b.priority, &b.id)));
    let mut plans = Vec::with_capacity(order.len());
    let mut analyzed = 0u32;
    for cam in order {
        let chosen = if cam.sub_stream {
            (1..=mode.max_fps()).rev().find(|f| demand(*f) <= budget)
        } else {
            None
        };
        let (analysis, fps, reason) = match chosen {
            Some(f) => {
                budget = budget.saturating_sub(demand(f));
                analyzed = analyzed.saturating_add(1);
                (true, f, "auto")
            }
            None if !cam.sub_stream => (false, 0, "no_sub_stream"),
            None => (false, 0, "capacity_exhausted"),
        };
        plans.push(CameraPlan {
            id: cam.id.clone(),
            record: true,
            analysis,
            provider: if analysis {
                eng.provider
            } else {
                Provider::None
            },
            model: eng.model,
            analysis_fps: fps,
            reason: reason.to_owned(),
        });
    }
    if plans.iter().any(|p| p.reason == "capacity_exhausted") {
        warnings.push("capacity_exhausted".to_owned());
    }
    let disk_budget = u64::from(sheet.disk_write_mbps)
        .saturating_mul(1_000)
        .saturating_mul(DISK_HEADROOM_PERCENT)
        .saturating_div(100);
    if record_kb_per_s(cameras) > disk_budget {
        warnings.push("disk_write_low".to_owned());
    }
    Ok(Profile {
        plans,
        warnings,
        analyzed,
    })
}
