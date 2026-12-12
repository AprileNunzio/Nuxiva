use serde::{Deserialize, Serialize};

const LOW: f32 = 0.3;
const MIN_FACE: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Visibility {
    pub face: f32,
    pub left_eye: f32,
    pub right_eye: f32,
    pub nose: f32,
    pub mouth: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Covering {
    LowerFace,
    Eyes,
    Full,
}

fn unit(v: f32) -> bool {
    v.is_finite() && (0.0..=1.0).contains(&v)
}

#[must_use]
pub fn detect(v: Visibility) -> Option<Covering> {
    if ![v.face, v.left_eye, v.right_eye, v.nose, v.mouth]
        .into_iter()
        .all(unit)
        || v.face < MIN_FACE
    {
        return None;
    }
    let eyes = v.left_eye < LOW && v.right_eye < LOW;
    let lower = v.nose < LOW && v.mouth < LOW;
    match (eyes, lower) {
        (true, true) => Some(Covering::Full),
        (true, false) => Some(Covering::Eyes),
        (false, true) => Some(Covering::LowerFace),
        _ => None,
    }
}
