use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{JoinHandle, sleep, spawn};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use nuxiva_cam_record::config::Config;
use nuxiva_nvr_calibrate::{CameraDecl, CameraPlan, Mode, Priority, Profile, calibrate};
use nuxiva_nvr_event::NoticeKind;
use nuxiva_nvr_store::{Journal, KeyRing};

use crate::error::{ArgoError, ArgoResult};
use crate::events_out::EventsOut;
use crate::keys::{ensure_day, load_ring, master, random, save_ring, write_private};
use crate::pipeline::{Pipeline, SIDE};
use crate::provider::SharedDetector;
use crate::reader::load_journal;
use crate::{grab, model, probe, settings_io};

const TICK: Duration = Duration::from_secs(2);
const RETRY: Duration = Duration::from_secs(5);

struct State {
    journal: Journal,
    ring: KeyRing,
    events: EventsOut,
    counts: BTreeMap<String, u64>,
    journal_path: PathBuf,
    ring_path: PathBuf,
    master: [u8; 32],
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn day_of(ms: u64) -> String {
    let days = i64::try_from(ms.checked_div(86_400_000).unwrap_or(0)).unwrap_or(0);
    let z = days.saturating_add(719_468);
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = doe
        .saturating_sub(doe.div_euclid(1_460))
        .saturating_add(doe.div_euclid(36_524))
        .saturating_sub(doe.div_euclid(146_096))
        .div_euclid(365);
    let y = yoe.saturating_add(era.saturating_mul(400));
    let doy = doe.saturating_sub(
        yoe.saturating_mul(365)
            .saturating_add(yoe.div_euclid(4))
            .saturating_sub(yoe.div_euclid(100)),
    );
    let mp = doy.saturating_mul(5).saturating_add(2).div_euclid(153);
    let d = doy
        .saturating_sub(mp.saturating_mul(153).saturating_add(2).div_euclid(5))
        .saturating_add(1);
    let m = if mp < 10 {
        mp.saturating_add(3)
    } else {
        mp.saturating_sub(9)
    };
    let y = if m <= 2 { y.saturating_add(1) } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

fn persist(state: &mut State, ts_ms: u64, payload: &[u8]) -> ArgoResult<()> {
    let day = day_of(ts_ms);
    if ensure_day(&mut state.ring, &day)? {
        save_ring(&state.ring_path, &state.ring, &state.master)?;
    }
    state
        .journal
        .append(&state.ring, &day, ts_ms, payload, random::<24>()?)
        .map_err(|_| ArgoError::Crypto)?;
    if let Some(record) = state.journal.last() {
        let mut line = serde_json::to_vec(record).map_err(|_| ArgoError::Io)?;
        line.push(b'\n');
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&state.journal_path)
            .map_err(|_| ArgoError::Io)?;
        std::io::Write::write_all(&mut file, &line).map_err(|_| ArgoError::Io)?;
    }
    Ok(())
}

fn handle(state: &Mutex<State>, camera: &str, notices: Vec<nuxiva_nvr_event::Notice>) {
    let Ok(mut guard) = state.lock() else {
        return;
    };
    for notice in notices {
        let now = now_ms();
        if let Ok(body) = serde_json::to_vec(&notice) {
            let _ = persist(&mut guard, now, &body);
        }
        if notice.kind == NoticeKind::New {
            let _ = guard.events.record(camera, notice.event.start_ms, now);
        }
        let count = guard.counts.entry(camera.to_owned()).or_insert(0);
        *count = count.saturating_add(1);
    }
}

struct CameraJob {
    camera: String,
    uri: String,
    ffmpeg: String,
    plan: CameraPlan,
    hw_decode: bool,
    detector: Option<SharedDetector>,
    state: Arc<Mutex<State>>,
    stop: Arc<AtomicBool>,
}

fn camera_loop(job: &CameraJob) {
    let CameraJob {
        camera,
        uri,
        ffmpeg,
        plan,
        hw_decode,
        detector,
        state,
        stop,
    } = job;
    let extras: Vec<Box<dyn nuxiva_nvr_infer::Detector>> = detector
        .iter()
        .map(|d| Box::new(d.clone()) as Box<dyn nuxiva_nvr_infer::Detector>)
        .collect();
    let fps = if plan.analysis { plan.analysis_fps } else { 2 };
    let Ok(mut pipeline) = Pipeline::new(camera, plan, extras, None) else {
        return;
    };
    let mut buffer = vec![0u8; SIDE.saturating_mul(SIDE).saturating_mul(3)];
    while !stop.load(Ordering::Relaxed) {
        if let Ok(mut child) = grab::spawn(ffmpeg, uri, fps, *hw_decode) {
            if let Some(mut out) = child.stdout.take() {
                while !stop.load(Ordering::Relaxed) && grab::read_frame(&mut out, &mut buffer) {
                    if let Ok(notices) = pipeline.step_rgb(&buffer, now_ms()) {
                        if !notices.is_empty() {
                            handle(state, camera, notices);
                        }
                    }
                }
            }
            let _ = child.kill();
            let _ = child.wait();
        }
        sleep(RETRY);
    }
}

fn decls(config: &Config) -> Vec<CameraDecl> {
    config
        .cameras
        .iter()
        .map(|c| CameraDecl {
            id: c.camera.clone(),
            priority: Priority::Perimeter,
            main_kbps: 4_000,
            sub_stream: true,
        })
        .collect()
}

fn write_status(dir: &Path, profile: &Profile, state: &Mutex<State>) {
    let counts = state.lock().map(|g| g.counts.clone()).unwrap_or_default();
    let body = serde_json::json!({
        "updated_ms": now_ms(),
        "profile": profile,
        "events": counts,
    });
    let _ = write_private(&dir.join("status.json"), body.to_string().as_bytes());
}

pub fn run(config_path: &Path, state_dir: &Path, halt: &AtomicBool) -> ArgoResult<()> {
    let config = Config::load(config_path).map_err(|_| ArgoError::Config)?;
    fs::create_dir_all(state_dir).map_err(|_| ArgoError::Io)?;
    let master_key = master(&state_dir.join("master.key"))?;
    let settings = settings_io::load(&state_dir.join("settings.bin"), &master_key, &config.root)?;
    let mut sheet = probe::measure(Path::new(&config.root));
    let hw_decode = probe::has_gpu(Path::new(&config.root));
    let models_dir = PathBuf::from(
        std::env::var("NUXIVA_NATIVE_HOME").unwrap_or_else(|_| "/opt/nuxiva-native".to_owned()),
    )
    .join("models");
    let detector = model::load(&models_dir).map(|mut d| {
        sheet.cpu_infer_per_s = model::bench(&mut d);
        SharedDetector::new(d)
    });
    let mode = match settings.mode.as_str() {
        "saver" => Mode::Saver,
        "accuracy" => Mode::Accuracy,
        _ => Mode::Balanced,
    };
    let profile = calibrate(&sheet, &decls(&config), mode).map_err(|_| ArgoError::Config)?;
    let events_path = config.events_file.clone().ok_or(ArgoError::Config)?;
    let ring_path = state_dir.join("keys.json");
    let ring = load_ring(&ring_path, &master_key)?;
    let state = Arc::new(Mutex::new(State {
        journal: load_journal(&state_dir.join("journal.ndjson"))?,
        ring,
        events: EventsOut::new(PathBuf::from(events_path)),
        counts: BTreeMap::new(),
        journal_path: state_dir.join("journal.ndjson"),
        ring_path,
        master: *master_key,
    }));
    let stop = Arc::new(AtomicBool::new(false));
    let mut handles: Vec<JoinHandle<()>> = Vec::new();
    for camera in &config.cameras {
        let Some(plan) = profile
            .plans
            .iter()
            .find(|p| p.id == camera.camera)
            .cloned()
        else {
            continue;
        };
        let job = CameraJob {
            camera: camera.camera.clone(),
            uri: camera.uri.clone(),
            ffmpeg: config.ffmpeg.clone(),
            plan,
            hw_decode,
            detector: detector.clone(),
            state: Arc::clone(&state),
            stop: Arc::clone(&stop),
        };
        handles.push(spawn(move || camera_loop(&job)));
    }
    while !halt.load(Ordering::Relaxed) {
        write_status(state_dir, &profile, &state);
        sleep(TICK);
    }
    stop.store(true, Ordering::Relaxed);
    for h in handles {
        let _ = h.join();
    }
    Ok(())
}
