use std::path::PathBuf;
use std::sync::Mutex;

use solar_domain::SolarResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Direct,
    Contained,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub timeout_ms: u64,
    pub max_output: usize,
    pub memory_bytes: u64,
    pub max_processes: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            timeout_ms: 120_000,
            max_output: 1 << 20,
            memory_bytes: 2 << 30,
            max_processes: 32,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
    pub limits: Limits,
    pub writable: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outcome {
    pub exit_code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub truncated: bool,
    pub timed_out: bool,
    pub duration_ms: u64,
}

pub trait ExecBackend: Send + Sync + core::fmt::Debug {
    fn level(&self) -> Level;
    fn run(&self, spec: &Spec) -> SolarResult<Outcome>;
}

#[derive(Debug)]
pub struct FakeBackend {
    level: Level,
    outcome: Outcome,
    pub seen: Mutex<Vec<Spec>>,
}

impl FakeBackend {
    #[must_use]
    pub fn new(level: Level, outcome: Outcome) -> Self {
        Self {
            level,
            outcome,
            seen: Mutex::new(Vec::new()),
        }
    }
}

impl ExecBackend for FakeBackend {
    fn level(&self) -> Level {
        self.level
    }

    fn run(&self, spec: &Spec) -> SolarResult<Outcome> {
        self.seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(spec.clone());
        Ok(self.outcome.clone())
    }
}
