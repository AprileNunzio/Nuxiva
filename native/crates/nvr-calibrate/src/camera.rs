use nuxiva_nvr_core::valid_id;
use serde::{Deserialize, Serialize};

use crate::error::{CalibrateError, CalibrateResult};

pub const MAX_CAMERAS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    Entrance,
    Perimeter,
    Interior,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraDecl {
    pub id: String,
    pub priority: Priority,
    pub main_kbps: u32,
    pub sub_stream: bool,
}

pub fn validate(cameras: &[CameraDecl]) -> CalibrateResult<()> {
    if cameras.len() > MAX_CAMERAS {
        return Err(CalibrateError::TooManyCameras);
    }
    if cameras.iter().any(|c| !valid_id(&c.id)) {
        return Err(CalibrateError::InvalidId);
    }
    Ok(())
}
