use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FrameStats {
    pub luma: f32,
    pub sharpness: f32,
    pub shift: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tamper {
    Covered,
    Blinded,
    Defocused,
    Moved,
}

const COVERED_LUMA: f32 = 0.04;
const BLINDED_LUMA: f32 = 0.96;
const DEFOCUS_RATIO: f32 = 0.35;
const MOVE_SHIFT: f32 = 0.25;
const MIN_BASELINE_SHARP: f32 = 0.05;

#[must_use]
pub fn detect(baseline: FrameStats, now: FrameStats) -> Option<Tamper> {
    let all = [
        baseline.luma,
        baseline.sharpness,
        baseline.shift,
        now.luma,
        now.sharpness,
        now.shift,
    ];
    if all.iter().any(|v| !v.is_finite() || *v < 0.0) {
        return None;
    }
    if now.luma < COVERED_LUMA && baseline.luma >= COVERED_LUMA * 2.0 {
        return Some(Tamper::Covered);
    }
    if now.luma > BLINDED_LUMA && baseline.luma <= BLINDED_LUMA - 0.1 {
        return Some(Tamper::Blinded);
    }
    if baseline.sharpness >= MIN_BASELINE_SHARP
        && now.sharpness < baseline.sharpness * DEFOCUS_RATIO
    {
        return Some(Tamper::Defocused);
    }
    if now.shift > MOVE_SHIFT {
        return Some(Tamper::Moved);
    }
    None
}
