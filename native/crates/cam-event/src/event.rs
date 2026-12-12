use serde::{Deserialize, Serialize};

use crate::error::EventError;
use crate::kind::Kind;
use crate::validate;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Camera,
    Detector,
    Audio,
    Sentinel,
    User,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneEvent {
    pub camera: String,
    pub room: String,
    pub kind: Kind,
    pub source: Source,
    pub label: String,
    pub confidence: f32,
    pub at_ms: u64,
    pub zone: String,
    pub bbox: Option<BBox>,
    pub text: String,
    pub clip: String,
}

impl SceneEvent {
    pub fn validate(&self) -> Result<(), EventError> {
        validate::segment(&self.camera)
            .then_some(())
            .ok_or(EventError::Camera)?;
        validate::optional_segment(&self.room)
            .then_some(())
            .ok_or(EventError::Room)?;
        validate::label(&self.label)
            .then_some(())
            .ok_or(EventError::Label)?;
        validate::optional_segment(&self.zone)
            .then_some(())
            .ok_or(EventError::Zone)?;
        validate::unit(self.confidence)
            .then_some(())
            .ok_or(EventError::Confidence)?;
        validate::timestamp(self.at_ms)
            .then_some(())
            .ok_or(EventError::Timestamp)?;
        validate::text(&self.text)
            .then_some(())
            .ok_or(EventError::Text)?;
        validate::optional_segment(&self.clip)
            .then_some(())
            .ok_or(EventError::Text)?;
        match self.bbox {
            Some(b) if !validate::bbox(b) => Err(EventError::BBox),
            _ => Ok(()),
        }
    }

    #[must_use]
    pub fn topic(&self) -> String {
        format!("scene.{}.{}", self.camera, self.kind.slug())
    }
}
