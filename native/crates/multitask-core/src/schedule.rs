use serde::Serialize;

use crate::error::{SplitError, SplitResult};
use crate::plan::{Kind, Task};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Wave {
    pub parallel: Vec<usize>,
    pub sequential: Vec<usize>,
}

pub fn waves(tasks: &[Task]) -> SplitResult<Vec<Wave>> {
    let count = tasks.len();
    let mut level: Vec<Option<usize>> = vec![None; count];
    let mut placed = 0_usize;
    let mut depth = 0_usize;
    while placed < count {
        let ready: Vec<usize> = tasks
            .iter()
            .filter(|t| level.get(t.id).copied().flatten().is_none())
            .filter(|t| {
                t.after
                    .iter()
                    .all(|d| level.get(*d).copied().flatten().is_some_and(|l| l < depth))
            })
            .map(|t| t.id)
            .collect();
        if ready.is_empty() {
            return Err(SplitError::Cycle);
        }
        for id in &ready {
            if let Some(slot) = level.get_mut(*id) {
                *slot = Some(depth);
            }
        }
        placed = placed.saturating_add(ready.len());
        depth = depth.saturating_add(1);
    }
    let mut out: Vec<Wave> = (0..depth)
        .map(|_| Wave {
            parallel: Vec::new(),
            sequential: Vec::new(),
        })
        .collect();
    for task in tasks {
        let Some(wave) = level
            .get(task.id)
            .copied()
            .flatten()
            .and_then(|l| out.get_mut(l))
        else {
            continue;
        };
        match task.kind {
            Kind::Ask => wave.parallel.push(task.id),
            Kind::Act => wave.sequential.push(task.id),
        }
    }
    Ok(out)
}
