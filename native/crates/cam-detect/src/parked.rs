use serde::Serialize;

use nuxiva_cam_zone::{Mode, Polygon};

use crate::obs::{Obs, distance, sorted};

const MOVE: f32 = 0.02;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Parked {
    pub dwell_ms: u64,
}

#[must_use]
pub fn detect(obs: &[Obs], zone: &Polygon, dwell_ms: u64) -> Option<Parked> {
    if !zone.valid() || dwell_ms == 0 {
        return None;
    }
    let list = sorted(obs)?;
    let last = list.last()?;
    if !zone.hits(last.bbox, Mode::Any) {
        return None;
    }
    let still_from = list
        .iter()
        .rev()
        .take_while(|o| distance(o, last) < MOVE)
        .last()?;
    let held = last.t_ms.saturating_sub(still_from.t_ms);
    (held >= dwell_ms).then_some(Parked { dwell_ms: held })
}
