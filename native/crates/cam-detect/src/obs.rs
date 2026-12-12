use serde::{Deserialize, Serialize};

use nuxiva_cam_zone::Rect;

pub const MAX_OBS: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Obs {
    pub t_ms: u64,
    pub bbox: Rect,
}

#[must_use]
pub fn sorted(obs: &[Obs]) -> Option<Vec<Obs>> {
    if obs.len() > MAX_OBS || !obs.iter().all(|o| o.bbox.valid()) {
        return None;
    }
    let mut out = obs.to_vec();
    out.sort_by_key(|o| o.t_ms);
    Some(out)
}

#[must_use]
pub fn area(o: &Obs) -> f32 {
    o.bbox.w * o.bbox.h
}

#[must_use]
pub fn distance(a: &Obs, b: &Obs) -> f32 {
    let (p, q) = (a.bbox.center(), b.bbox.center());
    (p.x - q.x).hypot(p.y - q.y)
}
