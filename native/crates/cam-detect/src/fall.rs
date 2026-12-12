use serde::Serialize;

use crate::obs::{Obs, distance, sorted};

const WINDOW_MS: u64 = 1500;
const STILL_MS: u64 = 2000;
const STILL_MOVE: f32 = 0.03;
const MIN_DROP: f32 = 0.12;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Fall {
    pub at_ms: u64,
    pub confidence: f32,
}

fn ratio(o: &Obs) -> f32 {
    o.bbox.w / o.bbox.h
}

#[must_use]
pub fn detect(obs: &[Obs]) -> Option<Fall> {
    let list = sorted(obs)?;
    for (i, start) in list.iter().enumerate() {
        if ratio(start) > 0.8 {
            continue;
        }
        let Some(down) = list
            .iter()
            .skip(i.saturating_add(1))
            .take_while(|o| o.t_ms.saturating_sub(start.t_ms) <= WINDOW_MS)
            .find(|o| ratio(o) > 1.2 && o.bbox.center().y - start.bbox.center().y > MIN_DROP)
        else {
            continue;
        };
        let after: Vec<&Obs> = list.iter().filter(|o| o.t_ms >= down.t_ms).collect();
        let last = after.last()?;
        if last.t_ms.saturating_sub(down.t_ms) < STILL_MS {
            continue;
        }
        if after.iter().all(|o| distance(o, down) < STILL_MOVE) {
            let drop = (down.bbox.center().y - start.bbox.center().y).min(0.5) / 0.5;
            return Some(Fall {
                at_ms: down.t_ms,
                confidence: (0.6 + 0.4 * drop).clamp(0.0, 1.0),
            });
        }
    }
    None
}
