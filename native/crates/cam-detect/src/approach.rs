use serde::Serialize;

use nuxiva_cam_zone::{Mode, Polygon};

use crate::obs::{Obs, area, sorted};

const MIN_SPAN_MS: u64 = 800;
const GROWTH: f32 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Approach {
    pub confidence: f32,
}

#[must_use]
pub fn detect(obs: &[Obs], zone: &Polygon) -> Option<Approach> {
    if !zone.valid() {
        return None;
    }
    let list = sorted(obs)?;
    let first = list.first()?;
    let last = list.last()?;
    if last.t_ms.saturating_sub(first.t_ms) < MIN_SPAN_MS || area(first) <= 0.0 {
        return None;
    }
    let grown = area(last) / area(first);
    let mid = list.get(list.len() / 2)?;
    let monotonic = area(mid) >= area(first) * 0.95 && area(last) >= area(mid) * 0.95;
    if grown >= GROWTH && monotonic && zone.hits(last.bbox, Mode::Center) {
        Some(Approach {
            confidence: (0.5 + (grown - GROWTH).min(2.0) / 4.0).clamp(0.0, 1.0),
        })
    } else {
        None
    }
}
