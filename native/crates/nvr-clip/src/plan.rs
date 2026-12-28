use nuxiva_nvr_core::{Catalog, Segment, valid_id};
use serde::{Deserialize, Serialize};

pub const MAX_CLIP_MS: u64 = 3_600_000;
pub const MAX_SEGMENTS: usize = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipError {
    InvalidCamera,
    InvalidRange,
    TooLong,
    Empty,
}

impl ClipError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidCamera => "nvr.clip.invalid_camera",
            Self::InvalidRange => "nvr.clip.invalid_range",
            Self::TooLong => "nvr.clip.too_long",
            Self::Empty => "nvr.clip.empty",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipRequest {
    pub camera: String,
    pub event_start_ms: u64,
    pub event_end_ms: u64,
    pub pre_ms: u64,
    pub post_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipPlan {
    pub camera: String,
    pub segments: Vec<String>,
    pub from_ms: u64,
    pub to_ms: u64,
    pub trim_start_ms: u64,
    pub trim_end_ms: u64,
}

pub fn plan_clip(catalog: &Catalog, request: &ClipRequest) -> Result<ClipPlan, ClipError> {
    if !valid_id(&request.camera) {
        return Err(ClipError::InvalidCamera);
    }
    if request.event_end_ms < request.event_start_ms {
        return Err(ClipError::InvalidRange);
    }
    let from = request.event_start_ms.saturating_sub(request.pre_ms);
    let to = request.event_end_ms.saturating_add(request.post_ms);
    if to.saturating_sub(from) > MAX_CLIP_MS {
        return Err(ClipError::TooLong);
    }
    let found: Vec<Segment> = catalog
        .range(&request.camera, from, to, MAX_SEGMENTS)
        .map_err(|_| ClipError::InvalidRange)?
        .into_iter()
        .filter(|s| s.video)
        .collect();
    let (Some(first), Some(last)) = (found.first(), found.last()) else {
        return Err(ClipError::Empty);
    };
    Ok(ClipPlan {
        camera: request.camera.clone(),
        segments: found.iter().map(|s| s.id.clone()).collect(),
        from_ms: first.start_ms,
        to_ms: last.end_ms(),
        trim_start_ms: from.saturating_sub(first.start_ms),
        trim_end_ms: last.end_ms().saturating_sub(to),
    })
}
