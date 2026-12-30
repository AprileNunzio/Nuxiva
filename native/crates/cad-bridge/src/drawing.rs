use serde::{Deserialize, Serialize};

use crate::error::{CadError, CadResult};

pub const MAX_ENTITIES: usize = 5000;
pub const MAX_LAYERS: usize = 64;
pub const MAX_TEXT: usize = 120;
const MAX_COORD: f64 = 1.0e6;

pub type Point = [f64; 2];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub name: String,
    pub color: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Entity {
    Line {
        layer: String,
        from: Point,
        to: Point,
    },
    Circle {
        layer: String,
        center: Point,
        radius: f64,
    },
    Rect {
        layer: String,
        min: Point,
        max: Point,
    },
    Text {
        layer: String,
        at: Point,
        height: f64,
        value: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drawing {
    pub name: String,
    pub layers: Vec<Layer>,
    pub entities: Vec<Entity>,
}

fn ident(value: &str, max: usize) -> bool {
    !value.is_empty()
        && value.len() <= max
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

fn point(p: &Point) -> bool {
    p.iter().all(|v| v.is_finite() && v.abs() <= MAX_COORD)
}

fn text_ok(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_TEXT
        && value.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(
                    c,
                    ' ' | '.' | ',' | '-' | '_' | ':' | '/' | '+' | '%' | '(' | ')'
                )
        })
}

impl Entity {
    #[must_use]
    pub fn layer(&self) -> &str {
        match self {
            Self::Line { layer, .. }
            | Self::Circle { layer, .. }
            | Self::Rect { layer, .. }
            | Self::Text { layer, .. } => layer,
        }
    }

    fn validate(&self) -> CadResult<()> {
        let ok = match self {
            Self::Line { from, to, .. } => {
                point(from)
                    && point(to)
                    && from
                        .iter()
                        .zip(to)
                        .any(|(a, b)| (a - b).abs() > f64::EPSILON)
            }
            Self::Circle { center, radius, .. } => {
                point(center) && radius.is_finite() && *radius > 0.0 && *radius <= MAX_COORD
            }
            Self::Rect { min, max, .. } => {
                point(min) && point(max) && min.first() < max.first() && min.get(1) < max.get(1)
            }
            Self::Text {
                at, height, value, ..
            } => {
                point(at)
                    && height.is_finite()
                    && *height > 0.0
                    && *height <= 10_000.0
                    && text_ok(value)
            }
        };
        if ok {
            Ok(())
        } else {
            Err(CadError::Invalid("entity"))
        }
    }
}

impl Drawing {
    pub fn parse(raw: &str) -> CadResult<Self> {
        serde_json::from_str(raw).map_err(|_| CadError::Malformed)
    }

    pub fn validate(&self) -> CadResult<()> {
        if !ident(&self.name, 48) {
            return Err(CadError::Invalid("name"));
        }
        if self.layers.is_empty() || self.layers.len() > MAX_LAYERS {
            return Err(CadError::Invalid("layers"));
        }
        if self.entities.len() > MAX_ENTITIES {
            return Err(CadError::Budget);
        }
        let mut seen: Vec<&str> = Vec::new();
        for layer in &self.layers {
            if !ident(&layer.name, 31) || layer.color == 0 || seen.contains(&layer.name.as_str()) {
                return Err(CadError::Invalid("layer"));
            }
            seen.push(&layer.name);
        }
        for entity in &self.entities {
            if !seen.contains(&entity.layer()) {
                return Err(CadError::Invalid("layer_ref"));
            }
            entity.validate()?;
        }
        Ok(())
    }
}
