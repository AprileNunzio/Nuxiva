use blender_bridge::Scene;
use serde::{Deserialize, Serialize};

use crate::cad::Drawing;
use crate::connectors::archicad::Query;
use crate::media::Clip;
use crate::part::Part;
use crate::workspace::Location;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum App {
    Godot,
    Unity,
    Unreal,
    Blender,
    Autocad,
    Archicad,
    Freecad,
    Krita,
    Ffmpeg,
}

impl App {
    pub const ALL: [Self; 9] = [
        Self::Godot,
        Self::Unity,
        Self::Unreal,
        Self::Blender,
        Self::Autocad,
        Self::Archicad,
        Self::Freecad,
        Self::Krita,
        Self::Ffmpeg,
    ];

    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Godot => "godot",
            Self::Unity => "unity",
            Self::Unreal => "unreal",
            Self::Blender => "blender",
            Self::Autocad => "autocad",
            Self::Archicad => "archicad",
            Self::Freecad => "freecad",
            Self::Krita => "krita",
            Self::Ffmpeg => "ffmpeg",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Plan,
    Run,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Op {
    Probe,
    CreateProject {
        name: String,
    },
    BuildScene {
        path: String,
        scene: Scene,
        #[serde(default)]
        dots: bool,
    },
    Inspect {
        path: String,
    },
    Import {
        source: Location,
        target: String,
    },
    Export {
        preset: String,
        output: String,
    },
    Render {
        scene: Scene,
        output: String,
    },
    Drawing {
        path: String,
        drawing: Drawing,
        #[serde(default)]
        dwg: Option<String>,
    },
    Query {
        query: Query,
    },
    Convert {
        source: Location,
        output: String,
    },
    Media {
        source: Location,
        output: String,
        clip: Clip,
    },
    Model {
        path: String,
        part: Part,
        #[serde(default)]
        exports: Vec<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OpKind {
    Probe,
    CreateProject,
    BuildScene,
    Inspect,
    Import,
    Export,
    Render,
    Drawing,
    Query,
    Convert,
    Media,
    Model,
}

impl Op {
    #[must_use]
    pub const fn kind(&self) -> OpKind {
        match self {
            Self::Probe => OpKind::Probe,
            Self::CreateProject { .. } => OpKind::CreateProject,
            Self::BuildScene { .. } => OpKind::BuildScene,
            Self::Inspect { .. } => OpKind::Inspect,
            Self::Import { .. } => OpKind::Import,
            Self::Export { .. } => OpKind::Export,
            Self::Render { .. } => OpKind::Render,
            Self::Drawing { .. } => OpKind::Drawing,
            Self::Query { .. } => OpKind::Query,
            Self::Convert { .. } => OpKind::Convert,
            Self::Media { .. } => OpKind::Media,
            Self::Model { .. } => OpKind::Model,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub app: App,
    pub project: Location,
    pub op: Op,
    #[serde(default = "plan_mode")]
    pub mode: Mode,
}

const fn plan_mode() -> Mode {
    Mode::Plan
}

#[must_use]
pub fn valid_label(raw: &str) -> bool {
    (1..=64).contains(&raw.len())
        && !raw.starts_with(' ')
        && !raw.ends_with(' ')
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b' ' | b'.'))
}
