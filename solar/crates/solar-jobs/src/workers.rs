use std::sync::{Arc, Mutex, MutexGuard};

use solar_domain::{JobId, SolarResult};

use crate::engine::Engine;
use crate::model::{JobRecord, JobState};

pub trait Runner: Send + Sync {
    fn run(&self, record: &JobRecord) -> Result<String, String>;
}

pub trait Notifier: Send + Sync {
    fn finished(&self, record: &JobRecord);
}

fn lock(engine: &Mutex<Engine>) -> MutexGuard<'_, Engine> {
    engine
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn run_next(
    engine: &Arc<Mutex<Engine>>,
    runner: &dyn Runner,
    notifier: &dyn Notifier,
) -> SolarResult<Option<JobId>> {
    let record = {
        let mut guard = lock(engine);
        let Some(job) = guard.claim_next()? else {
            return Ok(None);
        };
        guard.get(job)?.clone()
    };
    let outcome = runner.run(&record);
    let mut guard = lock(engine);
    if guard.get(record.id)?.state == JobState::Running {
        match outcome {
            Ok(summary) => guard.finish(record.id, Ok(summary))?,
            Err(key) => guard.finish(record.id, Err(&key))?,
        }
    }
    notifier.finished(guard.get(record.id)?);
    Ok(Some(record.id))
}
