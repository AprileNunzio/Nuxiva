use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use solar_domain::{SolarError, SolarResult};

use crate::backend::{ExecBackend, Level, Outcome, Spec};

#[derive(Debug, Default, Clone, Copy)]
pub struct ProcessBackend;

pub fn pump<R: Read + Send + 'static>(
    mut source: R,
    cap: usize,
) -> thread::JoinHandle<(Vec<u8>, bool)> {
    thread::spawn(move || {
        let mut kept = Vec::new();
        let mut truncated = false;
        let mut chunk = [0u8; 8192];
        loop {
            match source.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let room = cap.saturating_sub(kept.len());
                    let take = n.min(room);
                    if let Some(part) = chunk.get(..take) {
                        kept.extend_from_slice(part);
                    }
                    if take < n {
                        truncated = true;
                    }
                }
            }
        }
        (kept, truncated)
    })
}

impl ExecBackend for ProcessBackend {
    fn level(&self) -> Level {
        Level::Direct
    }

    fn run(&self, spec: &Spec) -> SolarResult<Outcome> {
        let started = Instant::now();
        let mut command = Command::new(&spec.program);
        command
            .args(&spec.args)
            .current_dir(&spec.cwd)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (key, value) in &spec.env {
            command.env(key, value);
        }
        if let Some((_, tmp)) = spec.env.iter().find(|(k, _)| k == "TEMP") {
            std::fs::create_dir_all(tmp).map_err(|e| SolarError::io("solar.error.exec.tmp", &e))?;
        }
        let mut child = command
            .spawn()
            .map_err(|e| SolarError::io("solar.error.exec.spawn", &e))?;
        let out = child.stdout.take().map(|s| pump(s, spec.limits.max_output));
        let err = child.stderr.take().map(|s| pump(s, spec.limits.max_output));
        let deadline = Duration::from_millis(spec.limits.timeout_ms);
        let mut timed_out = false;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if started.elapsed() >= deadline => {
                    timed_out = true;
                    child
                        .kill()
                        .map_err(|e| SolarError::io("solar.error.exec.kill", &e))?;
                    break child.wait().ok();
                }
                Ok(None) => thread::sleep(Duration::from_millis(5)),
                Err(e) => return Err(SolarError::io("solar.error.exec.wait", &e)),
            }
        };
        let (stdout, cut_out) =
            out.map_or_else(|| (Vec::new(), false), |h| h.join().unwrap_or_default());
        let (stderr, cut_err) =
            err.map_or_else(|| (Vec::new(), false), |h| h.join().unwrap_or_default());
        Ok(Outcome {
            exit_code: status.and_then(|s| s.code()),
            stdout,
            stderr,
            truncated: cut_out || cut_err,
            timed_out,
            duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        })
    }
}
