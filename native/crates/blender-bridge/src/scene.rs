use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::error::{BridgeError, BridgeResult};

pub const MAX_OBJECTS: usize = 256;
pub const MAX_LIGHTS: usize = 32;
pub const MAX_KEYFRAMES: usize = 64;
pub const MAX_FRAMES: u32 = 600;
pub const MAX_PIXELS: u32 = 3840 * 2160;
const MAX_COORD: f32 = 10_000.0;

pub type Vec3 = [f32; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Cube,
    Sphere,
    Cylinder,
    Cone,
    Torus,
    Plane,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LightKind {
    Point,
    Sun,
    Spot,
    Area,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Output {
    Still,
    Frames,
    Video,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub color: Vec3,
    #[serde(default)]
    pub metallic: f32,
    #[serde(default = "half")]
    pub roughness: f32,
    #[serde(default)]
    pub emission: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keyframe {
    pub frame: u32,
    #[serde(default)]
    pub location: Option<Vec3>,
    #[serde(default)]
    pub rotation_deg: Option<Vec3>,
    #[serde(default)]
    pub scale: Option<Vec3>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Object {
    pub name: String,
    pub shape: Shape,
    #[serde(default)]
    pub location: Vec3,
    #[serde(default)]
    pub rotation_deg: Vec3,
    #[serde(default = "unit")]
    pub scale: Vec3,
    pub material: Material,
    #[serde(default)]
    pub keyframes: Vec<Keyframe>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Light {
    pub kind: LightKind,
    pub location: Vec3,
    #[serde(default)]
    pub rotation_deg: Vec3,
    #[serde(default = "white")]
    pub color: Vec3,
    pub energy: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    pub location: Vec3,
    pub target: Vec3,
    #[serde(default = "lens")]
    pub lens_mm: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct World {
    pub color: Vec3,
    pub strength: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Render {
    pub width: u32,
    pub height: u32,
    pub samples: u32,
    #[serde(default = "first")]
    pub frame_start: u32,
    #[serde(default = "first")]
    pub frame_end: u32,
    #[serde(default = "fps")]
    pub fps: u32,
    pub output: Output,
    #[serde(default)]
    pub denoise: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub render: Render,
    pub camera: Camera,
    #[serde(default = "dark")]
    pub world: World,
    pub objects: Vec<Object>,
    #[serde(default)]
    pub lights: Vec<Light>,
}

const fn half() -> f32 {
    0.5
}

const fn unit() -> Vec3 {
    [1.0; 3]
}

const fn white() -> Vec3 {
    [1.0; 3]
}

const fn lens() -> f32 {
    50.0
}

const fn first() -> u32 {
    1
}

const fn fps() -> u32 {
    24
}

const fn dark() -> World {
    World {
        color: [0.05; 3],
        strength: 1.0,
    }
}

fn within(value: f32, low: f32, high: f32) -> bool {
    value.is_finite() && value >= low && value <= high
}

fn check(ok: bool, what: &'static str) -> BridgeResult<()> {
    if ok {
        Ok(())
    } else {
        Err(BridgeError::Invalid(what))
    }
}

fn vec_in(v: Vec3, low: f32, high: f32) -> bool {
    v.iter().all(|c| within(*c, low, high))
}

fn distinct(a: Vec3, b: Vec3) -> bool {
    a.iter()
        .zip(b.iter())
        .map(|(x, y)| (x - y).abs())
        .fold(0.0, f32::max)
        > 1e-3
}

fn valid_name(name: &str) -> bool {
    (1..=48).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

impl Material {
    fn validate(&self) -> BridgeResult<()> {
        check(vec_in(self.color, 0.0, 1.0), "material.color")?;
        check(within(self.metallic, 0.0, 1.0), "material.metallic")?;
        check(within(self.roughness, 0.0, 1.0), "material.roughness")?;
        check(within(self.emission, 0.0, 100.0), "material.emission")
    }
}

impl Render {
    fn validate(&self) -> BridgeResult<()> {
        check((16..=3840).contains(&self.width), "render.width")?;
        check((16..=3840).contains(&self.height), "render.height")?;
        check(
            self.width.saturating_mul(self.height) <= MAX_PIXELS,
            "render.pixels",
        )?;
        check((1..=4096).contains(&self.samples), "render.samples")?;
        check((1..=120).contains(&self.fps), "render.fps")?;
        check(
            self.frame_start >= 1 && self.frame_end >= self.frame_start,
            "render.frames",
        )?;
        check(self.frames() <= MAX_FRAMES, "render.frames")?;
        check(
            self.output != Output::Still || self.frame_end == self.frame_start,
            "render.output",
        )
    }

    #[must_use]
    pub fn frames(&self) -> u32 {
        self.frame_end
            .saturating_sub(self.frame_start)
            .saturating_add(1)
    }
}

impl Object {
    fn validate(&self, render: &Render) -> BridgeResult<()> {
        check(valid_name(&self.name), "object.name")?;
        check(
            vec_in(self.location, -MAX_COORD, MAX_COORD),
            "object.location",
        )?;
        check(
            vec_in(self.rotation_deg, -3600.0, 3600.0),
            "object.rotation",
        )?;
        check(vec_in(self.scale, 0.001, 1000.0), "object.scale")?;
        self.material.validate()?;
        check(self.keyframes.len() <= MAX_KEYFRAMES, "object.keyframes")?;
        for key in &self.keyframes {
            check(
                (render.frame_start..=render.frame_end).contains(&key.frame),
                "keyframe.frame",
            )?;
            check(
                key.location
                    .is_none_or(|v| vec_in(v, -MAX_COORD, MAX_COORD)),
                "keyframe.location",
            )?;
            check(
                key.rotation_deg.is_none_or(|v| vec_in(v, -3600.0, 3600.0)),
                "keyframe.rotation",
            )?;
            check(
                key.scale.is_none_or(|v| vec_in(v, 0.001, 1000.0)),
                "keyframe.scale",
            )?;
        }
        Ok(())
    }
}

impl Light {
    fn validate(&self) -> BridgeResult<()> {
        check(
            vec_in(self.location, -MAX_COORD, MAX_COORD),
            "light.location",
        )?;
        check(vec_in(self.rotation_deg, -3600.0, 3600.0), "light.rotation")?;
        check(vec_in(self.color, 0.0, 1.0), "light.color")?;
        check(within(self.energy, 0.0, 1_000_000.0), "light.energy")
    }
}

impl Scene {
    pub fn parse(raw: &str) -> BridgeResult<Self> {
        let scene: Self = serde_json::from_str(raw).map_err(|_| BridgeError::Malformed)?;
        scene.validate()?;
        Ok(scene)
    }

    pub fn validate(&self) -> BridgeResult<()> {
        self.render.validate()?;
        check(
            vec_in(self.camera.location, -MAX_COORD, MAX_COORD),
            "camera.location",
        )?;
        check(
            vec_in(self.camera.target, -MAX_COORD, MAX_COORD),
            "camera.target",
        )?;
        check(
            distinct(self.camera.location, self.camera.target),
            "camera.target",
        )?;
        check(within(self.camera.lens_mm, 8.0, 300.0), "camera.lens")?;
        check(vec_in(self.world.color, 0.0, 1.0), "world.color")?;
        check(within(self.world.strength, 0.0, 100.0), "world.strength")?;
        check(
            !self.objects.is_empty() && self.objects.len() <= MAX_OBJECTS,
            "objects",
        )?;
        check(self.lights.len() <= MAX_LIGHTS, "lights")?;
        let mut names = HashSet::with_capacity(self.objects.len());
        for object in &self.objects {
            object.validate(&self.render)?;
            check(names.insert(object.name.as_str()), "object.name")?;
        }
        self.lights.iter().try_for_each(Light::validate)
    }

    #[must_use]
    pub fn cost(&self) -> u64 {
        u64::from(self.render.width)
            .saturating_mul(u64::from(self.render.height))
            .saturating_mul(u64::from(self.render.samples))
            .saturating_mul(u64::from(self.render.frames()))
    }

    pub fn to_json(&self) -> BridgeResult<String> {
        serde_json::to_string(self).map_err(|_| BridgeError::Malformed)
    }
}
