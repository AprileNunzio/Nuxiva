use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread::available_parallelism;

use crate::inventory::{Gpu, GpuKind, Inventory};
use crate::parse::{df_disks, mem_total_mb, render_nodes};

fn cores() -> u32 {
    available_parallelism().map_or(1, |n| u32::try_from(n.get()).unwrap_or(u32::MAX))
}

fn gpus() -> Vec<Gpu> {
    let mut found = Vec::new();
    if let Ok(entries) = fs::read_dir("/dev/dri") {
        let names: Vec<String> = entries
            .filter_map(Result::ok)
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        for node in render_nodes(names.iter().map(String::as_str)) {
            found.push(Gpu {
                kind: GpuKind::Render,
                node,
            });
        }
    }
    if Path::new("/dev/nvidiactl").exists() {
        found.push(Gpu {
            kind: GpuKind::Nvidia,
            node: "nvidiactl".to_owned(),
        });
    }
    if Path::new("/dev/dxg").exists() {
        found.push(Gpu {
            kind: GpuKind::Dxg,
            node: "dxg".to_owned(),
        });
    }
    found
}

fn disks(paths: &[String]) -> Vec<crate::inventory::Disk> {
    let mut all = Vec::new();
    for path in paths {
        if !path.starts_with('/') || path.contains('\0') {
            continue;
        }
        let Ok(out) = Command::new("df").arg("-Pk").arg("--").arg(path).output() else {
            continue;
        };
        if out.status.success() {
            let mut parsed = df_disks(&String::from_utf8_lossy(&out.stdout));
            for disk in &mut parsed {
                path.clone_into(&mut disk.path);
            }
            all.extend(parsed);
        }
    }
    all
}

#[must_use]
pub fn collect(paths: &[String]) -> Inventory {
    let meminfo = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    Inventory {
        cpu_cores: cores(),
        mem_mb: mem_total_mb(&meminfo),
        gpus: gpus(),
        disks: disks(paths),
    }
}
