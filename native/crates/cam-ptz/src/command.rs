use serde::{Deserialize, Serialize};

use nuxiva_cam_proto::{CamError, CamResult};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Move { pan: f32, tilt: f32, zoom: f32 },
    Absolute { pan: f32, tilt: f32, zoom: f32 },
    Stop,
    Presets,
    Goto { preset: String },
    SetPreset { name: String },
    RemovePreset { preset: String },
}

fn axis(v: f32) -> bool {
    v.is_finite() && (-1.0..=1.0).contains(&v)
}

fn token(raw: &str) -> bool {
    (1..=64).contains(&raw.len())
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

fn label(raw: &str) -> bool {
    (1..=40).contains(&raw.chars().count()) && !raw.chars().any(char::is_control)
}

impl Command {
    pub fn validate(&self) -> CamResult<()> {
        let ok = match self {
            Self::Move { pan, tilt, zoom } | Self::Absolute { pan, tilt, zoom } => {
                axis(*pan) && axis(*tilt) && axis(*zoom)
            }
            Self::Stop | Self::Presets => true,
            Self::Goto { preset } | Self::RemovePreset { preset } => token(preset),
            Self::SetPreset { name } => label(name),
        };
        if ok {
            Ok(())
        } else {
            Err(CamError::InvalidInput)
        }
    }
}
