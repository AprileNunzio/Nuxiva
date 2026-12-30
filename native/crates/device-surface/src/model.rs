use serde::{Deserialize, Serialize};

use crate::error::SurfaceError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    Phone,
    Tablet,
    Tv,
    WallPanel,
}

impl Platform {
    pub fn parse(value: &str) -> Result<Self, SurfaceError> {
        match value {
            "phone" => Ok(Self::Phone),
            "tablet" => Ok(Self::Tablet),
            "tv" => Ok(Self::Tv),
            "wall_panel" => Ok(Self::WallPanel),
            _ => Err(SurfaceError::Platform),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Overlay {
    Window,
    Notification,
    Ambient,
    Foreground,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Listening {
    Background,
    ForegroundOnly,
    PushToTalk,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Input {
    Touch,
    Dpad,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct Grants {
    pub overlay_window: bool,
    pub microphone: bool,
    pub foreground_service: bool,
    pub remote_mic: bool,
    pub screen_on: bool,
    pub battery_ok: bool,
}
