#![forbid(unsafe_code)]

mod error;
mod plan;
mod run;
mod scene;

pub use error::{BridgeError, BridgeResult};
pub use plan::{Budget, RENDER_SCRIPT, RenderPlan, SCENE_NAME, SCRIPT_NAME, argv};
pub use run::execute;
pub use scene::{
    Camera, Keyframe, Light, LightKind, MAX_FRAMES, MAX_KEYFRAMES, MAX_LIGHTS, MAX_OBJECTS,
    MAX_PIXELS, Material, Object, Output, Render, Scene, Shape, Vec3, World,
};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
