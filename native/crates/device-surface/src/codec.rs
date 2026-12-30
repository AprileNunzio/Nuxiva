use crate::error::SurfaceError;
use crate::model::{Grants, Platform};
use crate::resolve::{declaration, resolve};

const OVERLAY_WINDOW: i32 = 1;
const MICROPHONE: i32 = 1 << 1;
const FOREGROUND_SERVICE: i32 = 1 << 2;
const REMOTE_MIC: i32 = 1 << 3;
const SCREEN_ON: i32 = 1 << 4;
const BATTERY_OK: i32 = 1 << 5;

impl Platform {
    pub fn from_code(code: i32) -> Result<Self, SurfaceError> {
        match code {
            0 => Ok(Self::Phone),
            1 => Ok(Self::Tablet),
            2 => Ok(Self::Tv),
            3 => Ok(Self::WallPanel),
            _ => Err(SurfaceError::Platform),
        }
    }
}

impl Grants {
    #[must_use]
    pub const fn from_mask(mask: i32) -> Self {
        Self {
            overlay_window: mask & OVERLAY_WINDOW != 0,
            microphone: mask & MICROPHONE != 0,
            foreground_service: mask & FOREGROUND_SERVICE != 0,
            remote_mic: mask & REMOTE_MIC != 0,
            screen_on: mask & SCREEN_ON != 0,
            battery_ok: mask & BATTERY_OK != 0,
        }
    }
}

#[must_use]
pub fn resolve_coded(platform: i32, mask: i32) -> String {
    match Platform::from_code(platform) {
        Ok(platform) => declaration(&resolve(platform, Grants::from_mask(mask))).to_string(),
        Err(error) => serde_json::json!({"error": error.code()}).to_string(),
    }
}
