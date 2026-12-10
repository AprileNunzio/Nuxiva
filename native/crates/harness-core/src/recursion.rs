use crate::component::Policy;
use crate::compose::{Composition, compose, ranked};
use crate::edit::{Candidate, Scope};
use crate::error::{HarnessError, HarnessResult};
use crate::harness::Harness;
use crate::library::{Lesson, Library, Provenance};
use crate::probe::{Evidence, Executor, Metered, Proposer, Trace, probe};

pub const MAX_K: u8 = 8;
pub const MAX_EXECUTIONS: u32 = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Parallel,
    Sequential,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    pub k: u8,
    pub max_executions: u32,
    pub margin: i32,
}

impl Budget {
    pub fn new(k: u8, max_executions: u32, margin: i32) -> HarnessResult<Self> {
        if k == 0
            || k > MAX_K
            || max_executions == 0
            || max_executions > MAX_EXECUTIONS
            || margin < 0
        {
            return Err(HarnessError::InvalidBudget);
        }
        Ok(Self {
            k,
            max_executions,
            margin,
        })
    }
}

#[derive(Debug)]
pub struct Run<'a, E: Executor + ?Sized, P: Proposer + ?Sized> {
    pub executor: &'a E,
    pub proposer: &'a P,
    pub policy: &'a Policy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub harness: Harness,
    pub baseline: u16,
    pub score: u16,
    pub executions: u32,
    pub steps: u8,
    pub pending: Vec<Candidate>,
    pub lessons_added: usize,
    pub exhausted: bool,
}

fn record(
    library: &mut Library,
    domain: &str,
    evidence: &[Evidence],
    composition: &Composition,
) -> usize {
    let mut added = 0usize;
    for index in &composition.adopted {
        let Some(item) = evidence.get(*index) else {
            continue;
        };
        let text = item.candidate.rationale();
        if text.is_empty() {
            continue;
        }
        let lesson = Lesson {
            domain: domain.to_owned(),
            text,
            provenance: Provenance::SelfClaimed,
            gain: item.delta(),
            fingerprint: composition.harness.fingerprint(),
        };
        if matches!(library.add(lesson), Ok(true)) {
            added = added.saturating_add(1);
        }
    }
    added
}

struct Ctx<'a, E: Executor + ?Sized, P: Proposer + ?Sized> {
    run: &'a Run<'a, E, P>,
    meter: &'a Metered<'a, E>,
    task: &'a str,
    domain: &'a str,
    budget: Budget,
}

fn gather<E: Executor + ?Sized, P: Proposer + ?Sized>(
    ctx: &Ctx<'_, E, P>,
    base: &Harness,
    baseline: &Trace,
    library: &Library,
    count: usize,
    pending: &mut Vec<Candidate>,
) -> HarnessResult<Vec<Evidence>> {
    let mut candidates = Vec::new();
    for scope in [Scope::General, Scope::Domain] {
        let mut batch = ctx
            .run
            .proposer
            .propose(base, ctx.task, baseline, scope, library, count)?;
        batch.truncate(count);
        for candidate in &mut batch {
            candidate.scope = scope;
        }
        candidates.extend(batch);
    }
    let report = probe(
        ctx.meter,
        base,
        baseline,
        candidates,
        ctx.task,
        ctx.run.policy,
    )?;
    pending.extend(report.pending);
    Ok(report.evidence)
}

fn parallel<E: Executor + ?Sized, P: Proposer + ?Sized>(
    ctx: &Ctx<'_, E, P>,
    base: &Harness,
    baseline: &Trace,
    library: &mut Library,
    pending: &mut Vec<Candidate>,
) -> HarnessResult<(Composition, usize, u8)> {
    let count = usize::from(ctx.budget.k);
    let evidence = gather(ctx, base, baseline, library, count, pending)?;
    let order = ranked(&evidence, ctx.budget.margin);
    let mut best = Composition {
        harness: base.clone(),
        score: baseline.score,
        adopted: Vec::new(),
    };
    for take in 1..=order.len().min(count) {
        let Some(selection) = order.get(..take) else {
            break;
        };
        match compose(
            ctx.meter,
            base,
            baseline.score,
            &evidence,
            selection,
            ctx.task,
            ctx.run.policy,
        ) {
            Ok(candidate) if candidate.score > best.score => best = candidate,
            Ok(_) => {}
            Err(HarnessError::Budget) => break,
            Err(other) => return Err(other),
        }
    }
    let added = record(library, ctx.domain, &evidence, &best);
    Ok((best, added, 1))
}

fn sequential<E: Executor + ?Sized, P: Proposer + ?Sized>(
    ctx: &Ctx<'_, E, P>,
    base: &Harness,
    baseline: &Trace,
    library: &mut Library,
    pending: &mut Vec<Candidate>,
) -> HarnessResult<(Composition, usize, u8)> {
    let mut current = Composition {
        harness: base.clone(),
        score: baseline.score,
        adopted: Vec::new(),
    };
    let mut trace = baseline.clone();
    let mut added = 0usize;
    let mut steps = 0u8;
    for _ in 0..ctx.budget.k {
        let evidence = match gather(ctx, &current.harness, &trace, library, 1, pending) {
            Ok(found) => found,
            Err(HarnessError::Budget) => break,
            Err(other) => return Err(other),
        };
        steps = steps.saturating_add(1);
        let order = ranked(&evidence, ctx.budget.margin);
        let next = match compose(
            ctx.meter,
            &current.harness,
            current.score,
            &evidence,
            &order,
            ctx.task,
            ctx.run.policy,
        ) {
            Ok(next) => next,
            Err(HarnessError::Budget) => break,
            Err(other) => return Err(other),
        };
        if next.score <= current.score {
            break;
        }
        added = added.saturating_add(record(library, ctx.domain, &evidence, &next));
        trace = Trace::new(next.score, 0, "");
        current = next;
    }
    Ok((current, added, steps))
}

pub fn run_mode<E: Executor + ?Sized, P: Proposer + ?Sized>(
    mode: Mode,
    run: &Run<'_, E, P>,
    base: &Harness,
    task: &str,
    domain: &str,
    budget: Budget,
    library: &mut Library,
) -> HarnessResult<Outcome> {
    let meter = Metered::new(run.executor, budget.max_executions);
    let baseline = meter.execute(base, task)?;
    let mut pending = Vec::new();
    let ctx = Ctx {
        run,
        meter: &meter,
        task,
        domain,
        budget,
    };
    let result = match mode {
        Mode::Parallel => parallel(&ctx, base, &baseline, library, &mut pending),
        Mode::Sequential => sequential(&ctx, base, &baseline, library, &mut pending),
    };
    let (composition, lessons_added, steps, exhausted) = match result {
        Ok((c, l, s)) => (c, l, s, false),
        Err(HarnessError::Budget) => (
            Composition {
                harness: base.clone(),
                score: baseline.score,
                adopted: Vec::new(),
            },
            0,
            0,
            true,
        ),
        Err(other) => return Err(other),
    };
    Ok(Outcome {
        harness: composition.harness,
        baseline: baseline.score,
        score: composition.score,
        executions: meter.used(),
        steps,
        pending,
        lessons_added,
        exhausted,
    })
}
