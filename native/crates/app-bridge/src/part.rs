use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::error::{LinkResult, check};

pub const MAX_SOLIDS: usize = 512;
const MAX_MM: f64 = 100_000.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Primitive {
    Box {
        length: f64,
        width: f64,
        height: f64,
    },
    Cylinder {
        radius: f64,
        height: f64,
    },
    Sphere {
        radius: f64,
    },
    Cone {
        radius1: f64,
        radius2: f64,
        height: f64,
    },
    Torus {
        radius1: f64,
        radius2: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Solid {
    pub name: String,
    pub shape: Primitive,
    #[serde(default)]
    pub position: [f64; 3],
    #[serde(default)]
    pub rotation_deg: [f64; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BooleanKind {
    Fuse,
    Cut,
    Common,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Boolean {
    pub name: String,
    pub kind: BooleanKind,
    pub base: String,
    pub tool: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub solids: Vec<Solid>,
    #[serde(default)]
    pub booleans: Vec<Boolean>,
}

fn size(v: f64) -> bool {
    v.is_finite() && v > 0.0 && v <= MAX_MM
}

fn ident(name: &str) -> bool {
    (1..=48).contains(&name.len())
        && name.bytes().next().is_some_and(|b| b.is_ascii_alphabetic())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

impl Primitive {
    fn valid(&self) -> bool {
        match *self {
            Self::Box {
                length,
                width,
                height,
            } => size(length) && size(width) && size(height),
            Self::Cylinder { radius, height } => size(radius) && size(height),
            Self::Sphere { radius } => size(radius),
            Self::Cone {
                radius1,
                radius2,
                height,
            } => {
                size(height)
                    && radius1.is_finite()
                    && radius2.is_finite()
                    && radius1 >= 0.0
                    && radius2 >= 0.0
                    && radius1.max(radius2) > 0.0
                    && radius1.max(radius2) <= MAX_MM
            }
            Self::Torus { radius1, radius2 } => size(radius1) && size(radius2) && radius2 < radius1,
        }
    }
}

impl Part {
    pub fn validate(&self) -> LinkResult<()> {
        check(
            !self.solids.is_empty() && self.solids.len() <= MAX_SOLIDS,
            "part.solids",
        )?;
        check(self.booleans.len() <= MAX_SOLIDS, "part.booleans")?;
        let mut names = HashSet::new();
        let mut used = HashSet::new();
        for solid in &self.solids {
            check(
                ident(&solid.name) && names.insert(solid.name.as_str()),
                "part.name",
            )?;
            check(solid.shape.valid(), "part.shape")?;
            check(
                solid
                    .position
                    .iter()
                    .all(|v| v.is_finite() && v.abs() <= MAX_MM),
                "part.position",
            )?;
            check(
                solid
                    .rotation_deg
                    .iter()
                    .all(|v| v.is_finite() && v.abs() <= 3600.0),
                "part.rotation",
            )?;
        }
        for op in &self.booleans {
            check(
                ident(&op.name)
                    && names.contains(op.base.as_str())
                    && names.contains(op.tool.as_str())
                    && op.base != op.tool,
                "part.boolean",
            )?;
            check(
                used.insert(op.base.as_str()) && used.insert(op.tool.as_str()),
                "part.boolean_reuse",
            )?;
            check(names.insert(op.name.as_str()), "part.name")?;
        }
        Ok(())
    }
}
