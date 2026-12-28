use std::fs;
use std::hint::black_box;
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use nuxiva_cam_hwscan::probe::collect;
use nuxiva_nvr_calibrate::HardwareSheet;

const SIDE: usize = 96;
const PASSES_PER_INFERENCE: u64 = 3_600;
const CPU_BUDGET: Duration = Duration::from_millis(150);
const DISK_CHUNK: usize = 1 << 20;
const DISK_CHUNKS: usize = 8;

fn conv_pass(src: &[u8], dst: &mut [u8]) {
    for y in 1..SIDE.saturating_sub(1) {
        for x in 1..SIDE.saturating_sub(1) {
            let mut acc = 0u32;
            for dy in 0..3usize {
                for dx in 0..3usize {
                    let index = y
                        .saturating_add(dy)
                        .saturating_sub(1)
                        .saturating_mul(SIDE)
                        .saturating_add(x.saturating_add(dx).saturating_sub(1));
                    acc = acc.saturating_add(u32::from(src.get(index).copied().unwrap_or(0)));
                }
            }
            if let Some(out) = dst.get_mut(y.saturating_mul(SIDE).saturating_add(x)) {
                *out = u8::try_from(acc.checked_div(9).unwrap_or(0)).unwrap_or(u8::MAX);
            }
        }
    }
}

#[must_use]
pub fn bench_cpu() -> u32 {
    let mut a: Vec<u8> = (0..SIDE.saturating_mul(SIDE))
        .map(|i| u8::try_from(i % 251).unwrap_or(0))
        .collect();
    let mut b = vec![0u8; a.len()];
    let start = Instant::now();
    let mut passes = 0u64;
    while start.elapsed() < CPU_BUDGET {
        conv_pass(&a, &mut b);
        std::mem::swap(&mut a, &mut b);
        passes = passes.saturating_add(1);
    }
    black_box(&a);
    let micros = u64::try_from(start.elapsed().as_micros())
        .unwrap_or(u64::MAX)
        .max(1);
    let per_second = passes
        .saturating_mul(1_000_000)
        .checked_div(micros)
        .unwrap_or(0);
    u32::try_from(per_second.checked_div(PASSES_PER_INFERENCE).unwrap_or(0)).unwrap_or(u32::MAX)
}

#[must_use]
pub fn bench_disk(dir: &Path) -> u32 {
    let path = dir.join(".argo-probe.tmp");
    let chunk = vec![0xA5u8; DISK_CHUNK];
    let start = Instant::now();
    let ok = (|| {
        let mut file = fs::File::create(&path).ok()?;
        for _ in 0..DISK_CHUNKS {
            file.write_all(&chunk).ok()?;
        }
        file.sync_all().ok()
    })()
    .is_some();
    let _ = fs::remove_file(&path);
    if !ok {
        return 0;
    }
    let millis = u64::try_from(start.elapsed().as_millis())
        .unwrap_or(u64::MAX)
        .max(1);
    let mb = u64::try_from(DISK_CHUNKS).unwrap_or(0);
    u32::try_from(mb.saturating_mul(1000).checked_div(millis).unwrap_or(0)).unwrap_or(u32::MAX)
}

#[must_use]
pub fn on_battery() -> bool {
    let Ok(entries) = fs::read_dir("/sys/class/power_supply") else {
        return false;
    };
    entries.filter_map(Result::ok).any(|e| {
        e.file_name().to_string_lossy().starts_with("BAT")
            && fs::read_to_string(e.path().join("status")).is_ok_and(|s| s.trim() == "Discharging")
    })
}

#[must_use]
pub fn measure(data_root: &Path) -> HardwareSheet {
    let root = data_root.to_string_lossy().into_owned();
    let inventory = collect(std::slice::from_ref(&root));
    HardwareSheet {
        cpu_cores: inventory.cpu_cores.max(1),
        mem_mb: inventory.mem_mb,
        cpu_infer_per_s: bench_cpu(),
        gpu: None,
        disk_write_mbps: bench_disk(data_root),
        disk_free_mb: inventory
            .disks
            .iter()
            .map(|d| d.free_mb)
            .fold(0u64, u64::saturating_add),
        on_battery: on_battery(),
    }
}

#[must_use]
pub fn has_gpu(data_root: &Path) -> bool {
    let root = data_root.to_string_lossy().into_owned();
    !collect(std::slice::from_ref(&root)).gpus.is_empty()
}
