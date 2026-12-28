use std::collections::HashMap;
use std::sync::Arc;

use solar_domain::{Clock, Entropy, JobId, ProjectId, SolarError, SolarResult};

use crate::journal::Journal;
use crate::model::{Class, Event, JobRecord, JobSpec, JobState, Reason};

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_running: usize,
    pub max_running_per_project: usize,
    pub max_jobs: usize,
    pub night_allowed: bool,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_running: 4,
            max_running_per_project: 2,
            max_jobs: 10_000,
            night_allowed: true,
        }
    }
}

pub struct Engine {
    jobs: HashMap<JobId, JobRecord>,
    order: Vec<JobId>,
    journal: Box<dyn Journal>,
    clock: Arc<dyn Clock>,
    entropy: Arc<dyn Entropy>,
    seq: u64,
    pub limits: Limits,
}

impl core::fmt::Debug for Engine {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Engine({} jobs)", self.jobs.len())
    }
}

fn apply(
    jobs: &mut HashMap<JobId, JobRecord>,
    order: &mut Vec<JobId>,
    at_ms: u64,
    event: &Event,
) -> SolarResult<()> {
    let missing = || SolarError::integrity("solar.error.jobs.unknown");
    match event {
        Event::Submitted { job, spec } => {
            order.push(*job);
            jobs.insert(
                *job,
                JobRecord {
                    id: *job,
                    spec: spec.clone(),
                    state: JobState::Queued,
                    reason: None,
                    summary: None,
                    error_key: None,
                    submitted_ms: at_ms,
                },
            );
        }
        Event::Started { job } | Event::ConsentGiven { job } | Event::Resumed { job } => {
            let r = jobs.get_mut(job).ok_or_else(missing)?;
            r.state = if matches!(event, Event::Resumed { .. }) {
                JobState::Queued
            } else {
                JobState::Running
            };
            r.reason = None;
        }
        Event::NeedsConsent { job } => {
            jobs.get_mut(job).ok_or_else(missing)?.state = JobState::WaitingConsent;
        }
        Event::Paused { job, reason } => {
            let r = jobs.get_mut(job).ok_or_else(missing)?;
            r.state = JobState::Paused;
            r.reason = Some(*reason);
        }
        Event::Succeeded { job, summary } => {
            let r = jobs.get_mut(job).ok_or_else(missing)?;
            r.state = JobState::Succeeded;
            r.summary = Some(summary.clone());
        }
        Event::Failed { job, key } => {
            let r = jobs.get_mut(job).ok_or_else(missing)?;
            r.state = JobState::Failed;
            r.error_key = Some(key.clone());
        }
        Event::Cancelled { job } => {
            jobs.get_mut(job).ok_or_else(missing)?.state = JobState::Cancelled;
        }
        Event::Expired { job } => jobs.get_mut(job).ok_or_else(missing)?.state = JobState::Expired,
    }
    Ok(())
}

impl Engine {
    pub fn recover(
        journal: Box<dyn Journal>,
        clock: Arc<dyn Clock>,
        entropy: Arc<dyn Entropy>,
    ) -> SolarResult<Self> {
        let mut jobs = HashMap::new();
        let mut order = Vec::new();
        let mut seq = 0u64;
        for (_, at_ms, event) in journal.replay()? {
            apply(&mut jobs, &mut order, at_ms, &event)?;
            seq = seq
                .checked_add(1)
                .ok_or(SolarError::limit("solar.error.jobs.full"))?;
        }
        let mut engine = Self {
            jobs,
            order,
            journal,
            clock,
            entropy,
            seq,
            limits: Limits::default(),
        };
        let interrupted: Vec<JobId> = engine
            .order
            .iter()
            .filter(|id| {
                engine.jobs.get(id).is_some_and(|r| {
                    matches!(r.state, JobState::Running | JobState::WaitingConsent)
                })
            })
            .copied()
            .collect();
        for job in interrupted {
            engine.record(&Event::Paused {
                job,
                reason: Reason::Restart,
            })?;
        }
        Ok(engine)
    }

    fn record(&mut self, event: &Event) -> SolarResult<()> {
        let at = self.clock.now_ms();
        self.journal.append(self.seq, at, event)?;
        apply(&mut self.jobs, &mut self.order, at, event)?;
        self.seq = self
            .seq
            .checked_add(1)
            .ok_or(SolarError::limit("solar.error.jobs.full"))?;
        Ok(())
    }

    fn state(&self, job: JobId) -> SolarResult<JobState> {
        self.jobs
            .get(&job)
            .map(|r| r.state)
            .ok_or(SolarError::not_found("solar.error.jobs.unknown"))
    }

    pub fn submit(&mut self, spec: JobSpec) -> SolarResult<JobId> {
        if self.jobs.len() >= self.limits.max_jobs {
            return Err(SolarError::limit("solar.error.jobs.full"));
        }
        let job = JobId::generate(self.entropy.as_ref())?;
        self.record(&Event::Submitted { job, spec })?;
        Ok(job)
    }

    pub fn get(&self, job: JobId) -> SolarResult<&JobRecord> {
        self.jobs
            .get(&job)
            .ok_or(SolarError::not_found("solar.error.jobs.unknown"))
    }

    #[must_use]
    pub fn list(&self, project: Option<ProjectId>) -> Vec<&JobRecord> {
        self.order
            .iter()
            .filter_map(|id| self.jobs.get(id))
            .filter(|r| project.is_none_or(|p| r.spec.project == p))
            .collect()
    }

    fn running(&self, project: Option<ProjectId>) -> usize {
        self.jobs
            .values()
            .filter(|r| r.state == JobState::Running && project.is_none_or(|p| r.spec.project == p))
            .count()
    }

    pub fn expire_due(&mut self) -> SolarResult<usize> {
        let now = self.clock.now_ms();
        let due: Vec<JobId> = self
            .order
            .iter()
            .filter_map(|id| self.jobs.get(id))
            .filter(|r| !r.state.terminal() && r.spec.deadline_ms.is_some_and(|d| now >= d))
            .map(|r| r.id)
            .collect();
        for job in &due {
            self.record(&Event::Expired { job: *job })?;
        }
        Ok(due.len())
    }

    pub fn claim_next(&mut self) -> SolarResult<Option<JobId>> {
        self.expire_due()?;
        if self.running(None) >= self.limits.max_running {
            return Ok(None);
        }
        let mut candidates: Vec<&JobRecord> = self
            .order
            .iter()
            .filter_map(|id| self.jobs.get(id))
            .filter(|r| r.state == JobState::Queued)
            .filter(|r| self.limits.night_allowed || r.spec.class != Class::Night)
            .filter(|r| self.running(Some(r.spec.project)) < self.limits.max_running_per_project)
            .collect();
        candidates.sort_by_key(|r| (r.spec.class, r.submitted_ms));
        let Some(job) = candidates.first().map(|r| r.id) else {
            return Ok(None);
        };
        self.record(&Event::Started { job })?;
        Ok(Some(job))
    }

    pub fn needs_consent(&mut self, job: JobId) -> SolarResult<()> {
        self.expect(job, &[JobState::Running])?;
        self.record(&Event::NeedsConsent { job })
    }

    pub fn consent_given(&mut self, job: JobId) -> SolarResult<()> {
        self.expect(job, &[JobState::WaitingConsent])?;
        self.record(&Event::ConsentGiven { job })
    }

    pub fn pause(&mut self, job: JobId, reason: Reason) -> SolarResult<()> {
        self.expect(job, &[JobState::Queued, JobState::Running])?;
        self.record(&Event::Paused { job, reason })
    }

    pub fn resume(&mut self, job: JobId) -> SolarResult<()> {
        self.expect(job, &[JobState::Paused])?;
        let record = self.get(job)?;
        if record.reason == Some(Reason::Restart) && record.spec.has_effects {
            return Err(SolarError::denied(
                "solar.error.jobs.resume_needs_confirmation",
            ));
        }
        self.record(&Event::Resumed { job })
    }

    pub fn resume_confirmed(&mut self, job: JobId) -> SolarResult<()> {
        self.expect(job, &[JobState::Paused])?;
        self.record(&Event::Resumed { job })
    }

    pub fn finish(&mut self, job: JobId, outcome: Result<String, &str>) -> SolarResult<()> {
        self.expect(job, &[JobState::Running])?;
        match outcome {
            Ok(summary) => self.record(&Event::Succeeded {
                job,
                summary: summary.chars().take(400).collect(),
            }),
            Err(key) => self.record(&Event::Failed {
                job,
                key: key.chars().take(120).collect(),
            }),
        }
    }

    pub fn cancel(&mut self, job: JobId) -> SolarResult<()> {
        let state = self.state(job)?;
        if state.terminal() {
            return Err(SolarError::conflict("solar.error.jobs.terminal"));
        }
        self.record(&Event::Cancelled { job })
    }

    fn expect(&self, job: JobId, allowed: &[JobState]) -> SolarResult<()> {
        let state = self.state(job)?;
        if allowed.contains(&state) {
            Ok(())
        } else {
            Err(SolarError::conflict("solar.error.jobs.bad_state"))
        }
    }
}
