use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{JoinHandle, sleep, spawn};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use nuxiva_nvr_core::{Catalog, Policy};

use crate::config::{CameraConfig, Config};
use crate::status::Shared;
use crate::{events, mark, reaper, scan, seal, worker};

const TICK: Duration = Duration::from_secs(2);
const REAP_EVERY_MS: u64 = 60_000;
const SEAL_EVERY_MS: u64 = 10_000;
const EVENT_PAD_MS: u64 = 30_000;

struct Running {
    camera: CameraConfig,
    stop: Arc<AtomicBool>,
    handle: JoinHandle<()>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn reap(config: &Config, shared: &Mutex<Shared>) {
    let root = Path::new(&config.root);
    let now = now_ms();
    let mut catalog = Catalog::new();
    for camera in &config.cameras {
        let segments =
            scan::camera_segments(root, &camera.camera, config.segment_s, camera.audio, now)
                .unwrap_or_default();
        for segment in segments {
            let _ = catalog.insert(segment);
        }
    }
    let overrides: BTreeMap<String, u64> = config
        .cameras
        .iter()
        .filter_map(|c| c.continuous_ms.map(|ms| (c.camera.clone(), ms)))
        .collect();
    let policy = Policy {
        continuous_ms: config.continuous_ms,
        event_ms: config.event_ms,
        quota_bytes: config.quota_bytes,
        event_pad_ms: EVENT_PAD_MS,
        continuous_overrides: overrides,
    };
    let times = config
        .events_file
        .as_deref()
        .map(|p| events::load(Path::new(p)))
        .unwrap_or_default();
    let plan = nuxiva_nvr_core::plan(&catalog, &policy, &times, now);
    let _ = mark::promote(root, &plan.promote);
    let victims: Vec<(String, String)> = plan
        .expire
        .iter()
        .chain(plan.evict.iter())
        .cloned()
        .collect();
    let removed = reaper::apply(root, &victims);
    if let Ok(mut guard) = shared.lock() {
        guard.evicted = guard
            .evicted
            .saturating_add(u64::try_from(removed).unwrap_or(0));
        guard.kept_bytes = plan.kept_bytes;
    }
}

fn seal_all(config: &Config, shared: &Mutex<Shared>) {
    let Some(key_path) = &config.key_file else {
        return;
    };
    let Ok(key) = seal::load_key(Path::new(key_path)) else {
        return;
    };
    let root = Path::new(&config.root);
    let now = now_ms();
    let sealed: usize = config
        .cameras
        .iter()
        .filter_map(|c| {
            seal::seal_camera(root, &c.camera, &key, config.segment_s, c.audio, now).ok()
        })
        .sum();
    if let Ok(mut guard) = shared.lock() {
        guard.sealed = guard
            .sealed
            .saturating_add(u64::try_from(sealed).unwrap_or(0));
    }
}

fn reconcile(
    config: &Config,
    running: &mut BTreeMap<String, Running>,
    shared: &Arc<Mutex<Shared>>,
) {
    let wanted: BTreeMap<&str, &CameraConfig> = config
        .cameras
        .iter()
        .map(|c| (c.camera.as_str(), c))
        .collect();
    let stale: Vec<String> = running
        .iter()
        .filter(|(id, r)| wanted.get(id.as_str()).is_none_or(|c| **c != r.camera))
        .map(|(id, _)| id.clone())
        .collect();
    for id in stale {
        if let Some(r) = running.remove(&id) {
            r.stop.store(true, Ordering::Relaxed);
            let _ = r.handle.join();
            if let Ok(mut guard) = shared.lock() {
                guard.forget(&id);
            }
        }
    }
    for camera in &config.cameras {
        if running.contains_key(&camera.camera) {
            continue;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let spec = config.spec(camera);
        let ffmpeg = config.ffmpeg.clone();
        let (flag, state) = (Arc::clone(&stop), Arc::clone(shared));
        let handle = spawn(move || worker::run(&ffmpeg, &spec, &flag, &state));
        running.insert(
            camera.camera.clone(),
            Running {
                camera: camera.clone(),
                stop,
                handle,
            },
        );
    }
}

pub fn run(path: &Path, halt: &AtomicBool) {
    let shared = Arc::new(Mutex::new(Shared::default()));
    let mut running: BTreeMap<String, Running> = BTreeMap::new();
    let mut last_reap = 0u64;
    let mut last_seal = 0u64;
    let mut current: Option<Config> = None;
    while !halt.load(Ordering::Relaxed) {
        if let Ok(config) = Config::load(path) {
            reconcile(&config, &mut running, &shared);
            current = Some(config);
        }
        if let Some(config) = &current {
            let now = now_ms();
            if now.saturating_sub(last_seal) >= SEAL_EVERY_MS {
                seal_all(config, &shared);
                last_seal = now;
            }
            if now.saturating_sub(last_reap) >= REAP_EVERY_MS {
                reap(config, &shared);
                last_reap = now;
            }
            if let Ok(guard) = shared.lock() {
                let _ = guard.write(Path::new(&config.status), now);
            }
        }
        sleep(TICK);
    }
    for r in running.values() {
        r.stop.store(true, Ordering::Relaxed);
    }
    for (_, r) in running {
        let _ = r.handle.join();
    }
}
