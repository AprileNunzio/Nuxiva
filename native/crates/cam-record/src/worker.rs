use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::backoff::Backoff;
use crate::command::RecordSpec;
use crate::error::RecordError;
use crate::status::{CameraState, Shared};

const POLL: Duration = Duration::from_millis(500);
const STABLE: Duration = Duration::from_mins(1);

fn spawn(ffmpeg: &str, spec: &RecordSpec) -> Result<Child, RecordError> {
    let args = spec.argv()?;
    fs::create_dir_all(Path::new(&spec.root).join(&spec.camera)).map_err(|_| RecordError::Io)?;
    Command::new(ffmpeg)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| RecordError::Io)
}

fn set(shared: &Mutex<Shared>, camera: &str, state: CameraState, restarts: u32) {
    if let Ok(mut guard) = shared.lock() {
        guard.set(camera, state, restarts);
    }
}

fn wait_or_stop(child: &mut Child, stop: &AtomicBool) -> bool {
    loop {
        if stop.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return false;
        }
        match child.try_wait() {
            Ok(None) => sleep(POLL),
            Ok(Some(_)) | Err(_) => return true,
        }
    }
}

fn pause(ms: u64, stop: &AtomicBool) {
    let until = Instant::now().checked_add(Duration::from_millis(ms));
    while until.is_some_and(|u| Instant::now() < u) && !stop.load(Ordering::Relaxed) {
        sleep(POLL);
    }
}

pub fn run(ffmpeg: &str, spec: &RecordSpec, stop: &Arc<AtomicBool>, shared: &Arc<Mutex<Shared>>) {
    let mut backoff = Backoff::new(1000, 60_000);
    let mut restarts: u32 = 0;
    while !stop.load(Ordering::Relaxed) {
        let started = Instant::now();
        match spawn(ffmpeg, spec) {
            Ok(mut child) => {
                set(shared, &spec.camera, CameraState::Recording, restarts);
                if !wait_or_stop(&mut child, stop) {
                    break;
                }
            }
            Err(_) => set(shared, &spec.camera, CameraState::Failed, restarts),
        }
        if started.elapsed() >= STABLE {
            backoff.reset();
        }
        restarts = restarts.saturating_add(1);
        set(shared, &spec.camera, CameraState::Retrying, restarts);
        pause(backoff.next_delay_ms(), stop);
    }
    set(shared, &spec.camera, CameraState::Stopped, restarts);
}
