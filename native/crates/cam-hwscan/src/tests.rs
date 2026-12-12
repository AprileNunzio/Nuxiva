use crate::inventory::{Disk, Gpu, GpuKind, Inventory};
use crate::parse::{df_disks, mem_total_mb, render_nodes};
use crate::plan::{AiClass, Decoder, plan};

fn inv(cores: u32, mem: u64, gpu: bool, free: u64) -> Inventory {
    Inventory {
        cpu_cores: cores,
        mem_mb: mem,
        gpus: if gpu {
            vec![Gpu {
                kind: GpuKind::Render,
                node: "renderD128".into(),
            }]
        } else {
            vec![]
        },
        disks: vec![Disk {
            path: "/".into(),
            total_mb: free.saturating_mul(2),
            free_mb: free,
        }],
    }
}

#[test]
fn memory_parsing() {
    assert_eq!(
        mem_total_mb("MemTotal:       16384000 kB\nMemFree: 1 kB\n"),
        16000
    );
    assert_eq!(mem_total_mb(""), 0);
}

#[test]
fn df_parsing() {
    let out = "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/sda1 2048000 1024000 1024000 50% /data\n";
    let disks = df_disks(out);
    assert_eq!(disks.len(), 1);
    assert_eq!(disks.first().map(|d| d.free_mb), Some(1000));
    assert!(df_disks("header only\nbroken line\n").is_empty());
}

#[test]
fn render_node_filter() {
    let nodes =
        render_nodes(["card0", "renderD129", "renderD128", "renderDx", "renderD"].into_iter());
    assert_eq!(
        nodes,
        vec!["renderD128".to_owned(), "renderD129".to_owned()]
    );
}

#[test]
fn small_box_is_conservative() {
    let p = plan(&inv(2, 1024, false, 5000));
    assert_eq!(p.decoder, Decoder::Software);
    assert_eq!(p.ai, AiClass::None);
    assert_eq!(p.max_live_streams, 2);
    assert!(p.warnings.contains(&"storage_low".to_owned()));
    assert!(p.warnings.contains(&"memory_low".to_owned()));
}

#[test]
fn big_box_with_gpu() {
    let p = plan(&inv(16, 32768, true, 2_000_000));
    assert_eq!(p.decoder, Decoder::Hardware);
    assert_eq!(p.ai, AiClass::Heavy);
    assert_eq!(p.max_record_streams, 64);
    assert_eq!(p.max_live_streams, 32);
    assert!(p.warnings.is_empty());
}

#[test]
fn no_disks_warns_and_zero_cores_clamps() {
    let mut i = inv(0, 0, false, 0);
    i.disks.clear();
    let p = plan(&i);
    assert_eq!(p.max_record_streams, 1);
    assert_eq!(p.max_live_streams, 1);
    assert!(p.warnings.contains(&"storage_unknown".to_owned()));
}
