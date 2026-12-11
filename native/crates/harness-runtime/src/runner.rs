use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use harness_core::{
    Budget, Harness, HarnessError, HarnessResult, Library, MAX_DOCUMENT_BYTES, Mode, Policy, Run,
};
use harness_night::{Night, Plan, Report, Task, Versioned, run_night};
use harness_sandbox::{Limits, SandboxExecutor, UnixTransport};
use reason_learn::GitStore;
use serde::Deserialize;

use crate::config::Config;
use crate::proposer::OllamaProposer;

const MAX_TASKS_FILE: u64 = 1024 * 1024;
const MAX_SECRET: u64 = 64 * 1024;
const MAX_SCORER: u64 = 256 * 1024;

fn fail(message: &str) -> HarnessError {
    HarnessError::Executor(message.to_owned())
}

pub fn read_bounded(path: &Path, max: u64) -> HarnessResult<Option<Vec<u8>>> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(fail("file unavailable")),
    };
    if !meta.is_file() || meta.len() > max {
        return Err(fail("file rejected"));
    }
    let mut data = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(max.saturating_add(1)).read_to_end(&mut data))
        .map_err(|_| fail("file unreadable"))?;
    if u64::try_from(data.len()).unwrap_or(u64::MAX) > max {
        return Err(fail("file rejected"));
    }
    Ok(Some(data))
}

pub fn read_secret(path: &Path) -> HarnessResult<String> {
    let data = read_bounded(path, MAX_SECRET)?.ok_or_else(|| fail("environment file missing"))?;
    let text = String::from_utf8(data).map_err(|_| fail("environment file malformed"))?;
    text.lines()
        .filter_map(|line| line.trim().split_once('='))
        .find(|(name, _)| *name == "NUXIVA_SECRET_KEY")
        .map(|(_, value)| value.trim().trim_matches(['\'', '"']).to_owned())
        .filter(|value| harness_sandbox::key_ok(value))
        .ok_or_else(|| fail("broker key not configured"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTask {
    domain: String,
    text: String,
}

pub fn load_tasks(path: &Path) -> HarnessResult<Vec<Task>> {
    let data = read_bounded(path, MAX_TASKS_FILE)?.ok_or_else(|| fail("task file missing"))?;
    let raw: Vec<RawTask> = serde_json::from_slice(&data).map_err(|_| HarnessError::Parse)?;
    if raw.len() > harness_night::MAX_TASKS {
        return Err(HarnessError::TooMany("tasks"));
    }
    raw.iter().map(|t| Task::new(&t.domain, &t.text)).collect()
}

pub fn write_private(path: &Path, content: &[u8]) -> HarnessResult<()> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| fail("invalid output path"))?;
    let temporary = path.with_file_name(format!(".{name}.tmp"));
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&temporary)
        .map_err(|_| fail("write failed"))?;
    let result = file
        .write_all(content)
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
        return Err(fail("write failed"));
    }
    Ok(())
}

fn minute_of_day(offset: i16) -> u16 {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let minutes = i64::try_from(seconds / 60)
        .unwrap_or(0)
        .saturating_add(i64::from(offset));
    u16::try_from(minutes.rem_euclid(1440)).unwrap_or(0)
}

pub fn run(config: &Config, clock: &dyn Fn() -> u16) -> HarnessResult<Report> {
    fs::create_dir_all(config.inbox()).map_err(|_| fail("data directory unavailable"))?;
    let key = read_secret(&config.env_file)?;
    let scorer = read_bounded(&config.scorer, MAX_SCORER)?.ok_or_else(|| fail("scorer missing"))?;
    let scorer = String::from_utf8(scorer).map_err(|_| fail("scorer malformed"))?;
    let tasks = load_tasks(&config.data_dir.join("tasks.json"))?;
    let base = match read_bounded(
        &config.data_dir.join("harness.json"),
        MAX_DOCUMENT_BYTES as u64,
    )? {
        Some(data) => Harness::from_json(&data)?,
        None => Harness::new(),
    };
    let library_path = config.data_dir.join("library.json");
    let mut library = match read_bounded(&library_path, 512 * 1024)? {
        Some(data) => Library::from_json(&data)?,
        None => Library::new(),
    };
    let transport = UnixTransport::new(&config.socket, Duration::from_secs(90))?;
    let executor = SandboxExecutor::new(
        transport,
        &key,
        &scorer,
        Limits::default(),
        config.min_strength,
    )?;
    let proposer = OllamaProposer::new(&config.ollama, &config.model, Duration::from_mins(5))?;
    let policy = Policy::strict();
    let run = Run {
        executor: &executor,
        proposer: &proposer,
        policy: &policy,
    };
    let budget = Budget::new(config.k, 64, 0)?;
    let plan = Plan::new(
        config.window,
        Mode::Parallel,
        budget,
        config.max_tasks,
        config.night_executions,
    )?;
    let mut store = Versioned(
        GitStore::init(&config.knowledge_dir).map_err(|_| fail("knowledge store unavailable"))?,
    );
    let inbox = config.inbox();
    let mut night = Night {
        run: &run,
        store: &mut store,
        inbox: &inbox,
        clock,
    };
    let report = run_night(&mut night, &plan, &base, &tasks, &mut library)?;
    write_private(&library_path, library.to_json()?.as_bytes())?;
    write_private(
        &config.data_dir.join("harness.json"),
        report.harness.to_json()?.as_bytes(),
    )?;
    Ok(report)
}

pub fn run_now(config: &Config) -> HarnessResult<Report> {
    let offset = config.utc_offset_minutes;
    run(config, &move || minute_of_day(offset))
}
