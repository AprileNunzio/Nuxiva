use crate::error::{HarnessError, HarnessResult};

pub const MAX_CANDIDATES: usize = 256;
pub const MAX_TASKS: usize = 256;

#[must_use]
pub fn dominates(a: &[u16], b: &[u16]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| x >= y)
        && a.iter().zip(b).any(|(x, y)| x > y)
}

fn validate(scores: &[Vec<u16>]) -> HarnessResult<usize> {
    if scores.len() > MAX_CANDIDATES {
        return Err(HarnessError::TooMany("candidates"));
    }
    let width = scores.first().map_or(0, Vec::len);
    if width > MAX_TASKS {
        return Err(HarnessError::TooMany("tasks"));
    }
    if scores.iter().any(|row| row.len() != width) {
        return Err(HarnessError::Parse);
    }
    Ok(width)
}

pub fn front(scores: &[Vec<u16>]) -> HarnessResult<Vec<usize>> {
    validate(scores)?;
    let mut kept = Vec::new();
    for (i, row) in scores.iter().enumerate() {
        let dominated = scores
            .iter()
            .enumerate()
            .any(|(j, other)| j != i && dominates(other, row));
        let duplicate = scores.iter().take(i).any(|other| other == row);
        if !dominated && !duplicate {
            kept.push(i);
        }
    }
    Ok(kept)
}

pub fn wins(scores: &[Vec<u16>], members: &[usize]) -> HarnessResult<Vec<u32>> {
    let width = validate(scores)?;
    let mut counts = vec![0u32; members.len()];
    for task in 0..width {
        let best = scores
            .iter()
            .filter_map(|row| row.get(task))
            .copied()
            .max()
            .unwrap_or(0);
        for (slot, member) in counts.iter_mut().zip(members) {
            let attains = scores
                .get(*member)
                .and_then(|row| row.get(task))
                .is_some_and(|value| *value == best);
            if attains {
                *slot = slot.saturating_add(1);
            }
        }
    }
    Ok(counts)
}

fn mix(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

pub fn pick(scores: &[Vec<u16>], seed: u64) -> HarnessResult<Option<usize>> {
    let members = front(scores)?;
    if members.is_empty() {
        return Ok(None);
    }
    let weights: Vec<u64> = wins(scores, &members)?
        .into_iter()
        .map(|w| u64::from(w.max(1)))
        .collect();
    let total = weights.iter().fold(0u64, |acc, w| acc.saturating_add(*w));
    let mut ticket = mix(seed).checked_rem(total).unwrap_or(0);
    for (member, weight) in members.iter().zip(&weights) {
        if ticket < *weight {
            return Ok(Some(*member));
        }
        ticket = ticket.saturating_sub(*weight);
    }
    Ok(members.last().copied())
}
