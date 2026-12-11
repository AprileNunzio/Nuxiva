use serde::Serialize;

use crate::error::{BridgeError, BridgeResult};
use crate::scene::{Output, Scene};

pub const RENDER_SCRIPT: &str = include_str!("../assets/render_scene.py");
pub const SCRIPT_NAME: &str = "main.py";
pub const SCENE_NAME: &str = "scene.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Budget {
    pub max_cost: u64,
    pub memory_mb: u32,
    pub wall_seconds: u32,
    pub output_bytes: u32,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            max_cost: 1920 * 1080 * 64 * 4,
            memory_mb: 1024,
            wall_seconds: 300,
            output_bytes: 8 << 20,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderPlan {
    pub scene_json: String,
    pub expected: Vec<String>,
    pub budget: Budget,
}

#[must_use]
pub fn argv(blender: &str, script: &str, scene: &str, out_dir: &str) -> Vec<String> {
    [
        blender,
        "--background",
        "--factory-startup",
        "--disable-autoexec",
        "-noaudio",
        "--python-exit-code",
        "1",
        "--python",
        script,
        "--",
        scene,
        out_dir,
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect()
}

fn expected(scene: &Scene) -> Vec<String> {
    match scene.render.output {
        Output::Still => vec!["render.png".to_owned()],
        Output::Video => vec!["video.mp4".to_owned()],
        Output::Frames => (scene.render.frame_start..=scene.render.frame_end)
            .map(|frame| format!("frame_{frame:04}.png"))
            .collect(),
    }
}

impl RenderPlan {
    pub fn new(scene: &Scene, budget: Budget) -> BridgeResult<Self> {
        scene.validate()?;
        if scene.cost() > budget.max_cost {
            return Err(BridgeError::Budget);
        }
        Ok(Self {
            scene_json: scene.to_json()?,
            expected: expected(scene),
            budget,
        })
    }

    #[must_use]
    pub fn missing<'a>(&'a self, produced: &[&str]) -> Vec<&'a str> {
        self.expected
            .iter()
            .map(String::as_str)
            .filter(|name| !produced.contains(name))
            .collect()
    }
}
