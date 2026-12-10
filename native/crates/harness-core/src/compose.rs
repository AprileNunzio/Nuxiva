use crate::component::Policy;
use crate::error::{HarnessError, HarnessResult};
use crate::harness::Harness;
use crate::probe::{Evidence, Executor};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Composition {
    pub harness: Harness,
    pub score: u16,
    pub adopted: Vec<usize>,
}

#[must_use]
pub fn ranked(evidence: &[Evidence], margin: i32) -> Vec<usize> {
    let mut order: Vec<usize> = evidence
        .iter()
        .enumerate()
        .filter(|(_, e)| e.delta() > margin)
        .map(|(i, _)| i)
        .collect();
    order.sort_by(|a, b| {
        let da = evidence.get(*a).map_or(i32::MIN, Evidence::delta);
        let db = evidence.get(*b).map_or(i32::MIN, Evidence::delta);
        db.cmp(&da).then(a.cmp(b))
    });
    order
}

pub fn compose<E: Executor + ?Sized>(
    executor: &E,
    base: &Harness,
    baseline: u16,
    evidence: &[Evidence],
    selection: &[usize],
    task: &str,
    policy: &Policy,
) -> HarnessResult<Composition> {
    let mut merged = base.clone();
    let mut adopted = Vec::new();
    for index in selection {
        let Some(item) = evidence.get(*index) else {
            continue;
        };
        if let Ok(next) = item.candidate.apply(&merged, policy) {
            merged = next;
            adopted.push(*index);
        }
    }
    let best_single = selection
        .iter()
        .filter_map(|i| evidence.get(*i).map(|e| (*i, e)))
        .max_by_key(|(_, e)| e.score);
    let Some((single_index, single)) = best_single else {
        return Ok(Composition {
            harness: base.clone(),
            score: baseline,
            adopted: Vec::new(),
        });
    };
    if adopted.len() <= 1 {
        return Ok(Composition {
            harness: single.harness.clone(),
            score: single.score,
            adopted: vec![single_index],
        });
    }
    match executor.execute(&merged, task) {
        Ok(trace) if trace.score >= single.score => Ok(Composition {
            harness: merged,
            score: trace.score,
            adopted,
        }),
        Ok(_) | Err(HarnessError::Executor(_)) => Ok(Composition {
            harness: single.harness.clone(),
            score: single.score,
            adopted: vec![single_index],
        }),
        Err(other) => Err(other),
    }
}
