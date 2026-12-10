use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::json;
use zeroize::Zeroizing;

use harness_core::{Executor, Harness, HarnessError, HarnessResult, MAX_SCORE, Trace};

use crate::transport::{Request, Transport};
use crate::wire::{EXECUTE_PATH, SIGNATURE_HEADER, TIMESTAMP_HEADER, key_ok, sign};

pub const MAX_SCORER_BYTES: usize = 256 * 1024;
pub const MAX_TASK_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub memory_mb: u16,
    pub cpus_tenths: u8,
    pub pids: u16,
    pub wall_seconds: u16,
    pub output_bytes: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            memory_mb: 128,
            cpus_tenths: 5,
            pids: 64,
            wall_seconds: 30,
            output_bytes: 64 * 1024,
        }
    }
}

impl Limits {
    pub fn validate(&self) -> HarnessResult<()> {
        let ok = (16..=1024).contains(&self.memory_mb)
            && (1..=20).contains(&self.cpus_tenths)
            && (8..=256).contains(&self.pids)
            && (1..=300).contains(&self.wall_seconds)
            && (1024..=8 * 1024 * 1024).contains(&self.output_bytes);
        if ok {
            Ok(())
        } else {
            Err(HarnessError::Executor("limits out of range".into()))
        }
    }
}

#[derive(Deserialize)]
struct Report {
    exit_code: i64,
    #[serde(default)]
    stdout: String,
    #[serde(default)]
    timed_out: bool,
    #[serde(default)]
    oom_killed: bool,
    #[serde(default)]
    strength: u8,
}

pub struct SandboxExecutor<T: Transport> {
    transport: T,
    key: Zeroizing<String>,
    scorer: String,
    limits: Limits,
    min_strength: u8,
    clock: fn() -> u64,
}

impl<T: Transport> fmt::Debug for SandboxExecutor<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SandboxExecutor")
            .field("limits", &self.limits)
            .field("min_strength", &self.min_strength)
            .finish_non_exhaustive()
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn fail(message: &str) -> HarnessError {
    HarnessError::Executor(message.to_owned())
}

impl<T: Transport> SandboxExecutor<T> {
    pub fn new(
        transport: T,
        key: &str,
        scorer: &str,
        limits: Limits,
        min_strength: u8,
    ) -> HarnessResult<Self> {
        limits.validate()?;
        if !key_ok(key) {
            return Err(fail("broker key is not configured"));
        }
        if scorer.trim().is_empty() || scorer.len() > MAX_SCORER_BYTES {
            return Err(fail("invalid scorer source"));
        }
        if !(1..=3).contains(&min_strength) {
            return Err(fail("invalid minimum isolation strength"));
        }
        Ok(Self {
            transport,
            key: Zeroizing::new(key.to_owned()),
            scorer: scorer.to_owned(),
            limits,
            min_strength,
            clock: now,
        })
    }

    #[must_use]
    pub fn with_clock(mut self, clock: fn() -> u64) -> Self {
        self.clock = clock;
        self
    }

    fn body(&self, harness: &Harness, task: &str) -> HarnessResult<Vec<u8>> {
        if task.len() > MAX_TASK_BYTES {
            return Err(fail("task too large"));
        }
        let spec = json!({
            "language": "python",
            "source": self.scorer,
            "limits": {
                "memory_mb": self.limits.memory_mb,
                "cpus": f64::from(self.limits.cpus_tenths) / 10.0,
                "pids": self.limits.pids,
                "wall_seconds": self.limits.wall_seconds,
                "output_bytes": self.limits.output_bytes,
            },
            "inputs": {
                "harness.json": STANDARD.encode(harness.to_json()?.as_bytes()),
                "task.txt": STANDARD.encode(task.as_bytes()),
            },
            "network": "none",
            "min_strength": self.min_strength,
            "egress_hosts": [],
        });
        serde_json::to_vec(&spec).map_err(|_| HarnessError::Parse)
    }
}

fn parse_score(stdout: &str) -> HarnessResult<u16> {
    let line = stdout
        .lines()
        .rev()
        .map(str::trim)
        .find_map(|l| l.strip_prefix("SCORE "))
        .ok_or_else(|| fail("scorer produced no score"))?;
    let score: u16 = line
        .trim()
        .parse()
        .map_err(|_| fail("scorer score is not a number"))?;
    if score > MAX_SCORE {
        return Err(fail("scorer score out of range"));
    }
    Ok(score)
}

impl<T: Transport> Executor for SandboxExecutor<T> {
    fn execute(&self, harness: &Harness, task: &str) -> HarnessResult<Trace> {
        let body = self.body(harness, task)?;
        let timestamp = (self.clock)();
        let signature = sign(&self.key, "POST", EXECUTE_PATH, timestamp, &body)?;
        let request = Request {
            method: "POST".into(),
            path: EXECUTE_PATH.into(),
            headers: vec![
                (TIMESTAMP_HEADER.into(), timestamp.to_string()),
                (SIGNATURE_HEADER.into(), signature),
            ],
            body,
        };
        let response = self.transport.send(&request)?;
        if response.status != 200 {
            return Err(HarnessError::Executor(format!(
                "broker status {}",
                response.status
            )));
        }
        let report: Report =
            serde_json::from_slice(&response.body).map_err(|_| fail("malformed broker report"))?;
        if report.exit_code != 0 || report.timed_out || report.oom_killed {
            return Err(fail("scorer did not complete"));
        }
        if report.strength < self.min_strength {
            return Err(fail("broker isolation weaker than required"));
        }
        let score = parse_score(&report.stdout)?;
        Ok(Trace::new(score, 0, &report.stdout))
    }
}
