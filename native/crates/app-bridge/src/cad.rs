use std::collections::HashSet;
use std::fmt::Write;

use serde::{Deserialize, Serialize};

use crate::error::{LinkResult, check};

pub const MAX_ENTITIES: usize = 20_000;
pub const MAX_LAYERS: usize = 128;
pub const MAX_POINTS: usize = 4096;
const MAX_COORD: f64 = 1.0e7;

pub type P2 = [f64; 2];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Units {
    Millimeters,
    Centimeters,
    Meters,
    Inches,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub name: String,
    #[serde(default = "white")]
    pub color: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Entity {
    Line {
        layer: String,
        from: P2,
        to: P2,
    },
    Polyline {
        layer: String,
        points: Vec<P2>,
        #[serde(default)]
        closed: bool,
    },
    Circle {
        layer: String,
        center: P2,
        radius: f64,
    },
    Arc {
        layer: String,
        center: P2,
        radius: f64,
        start_deg: f64,
        end_deg: f64,
    },
    Text {
        layer: String,
        at: P2,
        height: f64,
        value: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drawing {
    pub units: Units,
    pub layers: Vec<Layer>,
    pub entities: Vec<Entity>,
}

const fn white() -> u8 {
    7
}

fn coord(v: f64) -> bool {
    v.is_finite() && v.abs() <= MAX_COORD
}

fn point(p: P2) -> bool {
    coord(p[0]) && coord(p[1])
}

fn layer_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

fn text_ok(value: &str) -> bool {
    (1..=256).contains(&value.chars().count())
        && value.chars().all(|c| !c.is_control() && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}'))
}

impl Entity {
    fn layer(&self) -> &str {
        match self {
            Self::Line { layer, .. }
            | Self::Polyline { layer, .. }
            | Self::Circle { layer, .. }
            | Self::Arc { layer, .. }
            | Self::Text { layer, .. } => layer,
        }
    }

    fn validate(&self) -> LinkResult<()> {
        match self {
            Self::Line { from, to, .. } => check(point(*from) && point(*to), "cad.line"),
            Self::Polyline { points, closed, .. } => check(
                points.len() >= if *closed { 3 } else { 2 }
                    && points.len() <= MAX_POINTS
                    && points.iter().all(|p| point(*p)),
                "cad.polyline",
            ),
            Self::Circle { center, radius, .. } => check(
                point(*center) && coord(*radius) && *radius > 0.0,
                "cad.circle",
            ),
            Self::Arc {
                center,
                radius,
                start_deg,
                end_deg,
                ..
            } => check(
                point(*center)
                    && coord(*radius)
                    && *radius > 0.0
                    && start_deg.is_finite()
                    && end_deg.is_finite()
                    && start_deg.abs() <= 360.0
                    && end_deg.abs() <= 360.0,
                "cad.arc",
            ),
            Self::Text {
                at, height, value, ..
            } => check(
                point(*at) && coord(*height) && *height > 0.0 && text_ok(value),
                "cad.text",
            ),
        }
    }
}

impl Drawing {
    pub fn validate(&self) -> LinkResult<()> {
        check(
            !self.layers.is_empty() && self.layers.len() <= MAX_LAYERS,
            "cad.layers",
        )?;
        check(
            !self.entities.is_empty() && self.entities.len() <= MAX_ENTITIES,
            "cad.entities",
        )?;
        let mut names = HashSet::new();
        for layer in &self.layers {
            check(
                layer_name(&layer.name) && (1..=255).contains(&layer.color),
                "cad.layer",
            )?;
            check(names.insert(layer.name.to_ascii_uppercase()), "cad.layer")?;
        }
        for entity in &self.entities {
            check(
                names.contains(&entity.layer().to_ascii_uppercase()),
                "cad.layer_missing",
            )?;
            entity.validate()?;
        }
        Ok(())
    }

    #[must_use]
    pub const fn insunits(&self) -> u8 {
        match self.units {
            Units::Inches => 1,
            Units::Millimeters => 4,
            Units::Centimeters => 5,
            Units::Meters => 6,
        }
    }

    pub fn to_dxf(&self) -> LinkResult<String> {
        self.validate()?;
        let mut out = Dxf(String::with_capacity(
            self.entities.len().saturating_mul(96),
        ));
        out.head(self);
        out.tables(self);
        out.pair(0, "SECTION");
        out.pair(2, "ENTITIES");
        for entity in &self.entities {
            out.entity(entity);
        }
        out.pair(0, "ENDSEC");
        out.pair(0, "EOF");
        Ok(out.0)
    }
}

struct Dxf(String);

fn num(v: f64) -> String {
    let r = (v * 1e6).round() / 1e6;
    if r == 0.0 {
        "0".to_owned()
    } else {
        format!("{r}")
    }
}

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let _ = write!(out, "\\U+{:04X}", u32::from(c));
        }
    }
    out
}

impl Dxf {
    fn pair(&mut self, code: u16, value: &str) {
        let _ = write!(self.0, "{code}\r\n{value}\r\n");
    }

    fn real(&mut self, code: u16, value: f64) {
        self.pair(code, &num(value));
    }

    fn xy(&mut self, base: u16, p: P2) {
        self.real(base, p[0]);
        self.real(base.saturating_add(10), p[1]);
        self.real(base.saturating_add(20), 0.0);
    }

    fn head(&mut self, drawing: &Drawing) {
        self.pair(0, "SECTION");
        self.pair(2, "HEADER");
        self.pair(9, "$ACADVER");
        self.pair(1, "AC1009");
        self.pair(9, "$INSUNITS");
        self.pair(70, &drawing.insunits().to_string());
        self.pair(0, "ENDSEC");
    }

    fn tables(&mut self, drawing: &Drawing) {
        self.pair(0, "SECTION");
        self.pair(2, "TABLES");
        self.pair(0, "TABLE");
        self.pair(2, "LAYER");
        self.pair(70, &drawing.layers.len().to_string());
        for layer in &drawing.layers {
            self.pair(0, "LAYER");
            self.pair(2, &layer.name);
            self.pair(70, "0");
            self.pair(62, &layer.color.to_string());
            self.pair(6, "CONTINUOUS");
        }
        self.pair(0, "ENDTAB");
        self.pair(0, "ENDSEC");
    }

    fn entity(&mut self, entity: &Entity) {
        match entity {
            Entity::Line { layer, from, to } => {
                self.pair(0, "LINE");
                self.pair(8, layer);
                self.xy(10, *from);
                self.xy(11, *to);
            }
            Entity::Polyline {
                layer,
                points,
                closed,
            } => {
                self.pair(0, "POLYLINE");
                self.pair(8, layer);
                self.pair(66, "1");
                self.xy(10, [0.0, 0.0]);
                self.pair(70, if *closed { "1" } else { "0" });
                for p in points {
                    self.pair(0, "VERTEX");
                    self.pair(8, layer);
                    self.xy(10, *p);
                }
                self.pair(0, "SEQEND");
                self.pair(8, layer);
            }
            Entity::Circle {
                layer,
                center,
                radius,
            } => {
                self.pair(0, "CIRCLE");
                self.pair(8, layer);
                self.xy(10, *center);
                self.real(40, *radius);
            }
            Entity::Arc {
                layer,
                center,
                radius,
                start_deg,
                end_deg,
            } => {
                self.pair(0, "ARC");
                self.pair(8, layer);
                self.xy(10, *center);
                self.real(40, *radius);
                self.real(50, *start_deg);
                self.real(51, *end_deg);
            }
            Entity::Text {
                layer,
                at,
                height,
                value,
            } => {
                self.pair(0, "TEXT");
                self.pair(8, layer);
                self.xy(10, *at);
                self.real(40, *height);
                self.pair(1, &escape(value));
            }
        }
    }
}

#[must_use]
pub fn save_as_script(dwg: &str) -> String {
    format!("_.FILEDIA\r\n0\r\n_.SAVEAS\r\n2018\r\n\"{dwg}\"\r\n_.QUIT\r\n_Y\r\n")
}
