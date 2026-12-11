use blender_bridge::{LightKind, Object, Scene, Shape};
use serde_json::{Value, json};

use crate::error::{LinkError, LinkResult};
use crate::geometry::{self, Frame, V3, widen};

fn r(v: V3) -> Vec<f64> {
    v.iter().map(|c| geometry::round(*c)).collect()
}

fn primitive(frame: Frame, shape: Shape) -> LinkResult<(&'static str, V3)> {
    match (frame, shape) {
        (Frame::Unity | Frame::Unreal, Shape::Cube) => Ok(("cube", [2.0, 2.0, 2.0])),
        (Frame::Unity | Frame::Unreal, Shape::Sphere) => Ok(("sphere", [2.0, 2.0, 2.0])),
        (Frame::Unity, Shape::Cylinder) => Ok(("cylinder", [2.0, 1.0, 2.0])),
        (Frame::Unity, Shape::Plane) => Ok(("plane", [0.2, 1.0, 0.2])),
        (Frame::Unreal, Shape::Cylinder) => Ok(("cylinder", [2.0, 2.0, 2.0])),
        (Frame::Unreal, Shape::Cone) => Ok(("cone", [2.0, 2.0, 2.0])),
        (Frame::Unreal, Shape::Plane) => Ok(("plane", [2.0, 2.0, 1.0])),
        _ => Err(LinkError::Unsupported("shape")),
    }
}

fn motion(frame: Frame, object: &Object, fps: f64) -> (V3, f64) {
    let located: Vec<_> = object
        .keyframes
        .iter()
        .filter_map(|k| k.location.map(|l| (k.frame, l)))
        .collect();
    let rotated: Vec<_> = object
        .keyframes
        .iter()
        .filter_map(|k| k.rotation_deg.map(|r| (k.frame, r)))
        .collect();
    let span = |a: u32, b: u32| f64::from(b.saturating_sub(a)) / fps;
    let velocity = match (located.first(), located.last()) {
        (Some((fa, a)), Some((fb, b))) if span(*fa, *fb) > 0.0 => {
            let (pa, pb) = (
                geometry::point(frame, widen(*a)),
                geometry::point(frame, widen(*b)),
            );
            let t = span(*fa, *fb);
            [
                (pb[0] - pa[0]) / t,
                (pb[1] - pa[1]) / t,
                (pb[2] - pa[2]) / t,
            ]
        }
        _ => [0.0; 3],
    };
    let spin = match (rotated.first(), rotated.last()) {
        (Some((fa, a)), Some((fb, b))) if span(*fa, *fb) > 0.0 => {
            -(f64::from(b[2]) - f64::from(a[2])) / span(*fa, *fb)
        }
        _ => 0.0,
    };
    (velocity, spin)
}

fn object(frame: Frame, object: &Object, fps: f64) -> LinkResult<Value> {
    let (shape, base) = primitive(frame, object.shape)?;
    let rotation = geometry::rotation(frame, &geometry::euler_xyz(widen(object.rotation_deg)));
    let scale = geometry::axes(frame, widen(object.scale));
    let (velocity, spin) = motion(frame, object, fps);
    let m = &object.material;
    Ok(json!({
        "name": object.name,
        "shape": shape,
        "position": r(geometry::point(frame, widen(object.location))),
        "x_axis": r(geometry::column(&rotation, 0)),
        "up": r(geometry::column(&rotation, 1)),
        "forward": r(geometry::column(&rotation, 2)),
        "scale": r([scale[0] * base[0], scale[1] * base[1], scale[2] * base[2]]),
        "color": r(widen(m.color)),
        "metallic": f64::from(m.metallic),
        "roughness": f64::from(m.roughness),
        "emission": f64::from(m.emission),
        "velocity": r(velocity),
        "spin": geometry::round(spin),
    }))
}

fn kind(kind: LightKind) -> &'static str {
    match kind {
        LightKind::Point => "point",
        LightKind::Sun => "directional",
        LightKind::Spot => "spot",
        LightKind::Area => "area",
    }
}

#[must_use]
pub fn horizontal_fov(lens_mm: f32) -> f64 {
    (18.0 / f64::from(lens_mm)).atan().to_degrees() * 2.0
}

pub fn scene_job(frame: Frame, scene: &Scene, path: &str, dots: bool) -> LinkResult<Value> {
    scene.validate()?;
    let fps = f64::from(scene.render.fps);
    let objects = scene
        .objects
        .iter()
        .map(|o| object(frame, o, fps))
        .collect::<LinkResult<Vec<_>>>()?;
    let lights: Vec<Value> = scene
        .lights
        .iter()
        .map(|l| {
            let energy = f64::from(l.energy);
            json!({
                "kind": kind(l.kind),
                "position": r(geometry::point(frame, widen(l.location))),
                "direction": r(geometry::direction(frame, geometry::light_direction(widen(l.rotation_deg)))),
                "color": r(widen(l.color)),
                "intensity": geometry::round(if l.kind == LightKind::Sun { (energy / 3.0).min(16.0) } else { (energy / 100.0).min(16.0) }),
                "range": geometry::round((energy.sqrt() * 1.5).clamp(5.0, 4096.0) * if frame == Frame::Unreal { 100.0 } else { 1.0 }),
            })
        })
        .collect();
    let hfov = horizontal_fov(scene.camera.lens_mm);
    let aspect = f64::from(scene.render.height) / f64::from(scene.render.width);
    let vfov = ((hfov.to_radians() / 2.0).tan() * aspect)
        .atan()
        .to_degrees()
        * 2.0;
    Ok(json!({
        "version": 1,
        "op": "build_scene",
        "path": path,
        "dots": dots,
        "objects": objects,
        "lights": lights,
        "camera": {
            "position": r(geometry::point(frame, widen(scene.camera.location))),
            "target": r(geometry::point(frame, widen(scene.camera.target))),
            "fov": geometry::round(if frame == Frame::Unity { vfov } else { hfov }),
        },
        "world": {"color": r(widen(scene.world.color)), "strength": f64::from(scene.world.strength)},
    }))
}

#[must_use]
pub fn simple_job(op: &str, path: &str, extra: Value) -> Value {
    let mut job = json!({"version": 1, "op": op, "path": path});
    if let (Some(target), Value::Object(more)) = (job.as_object_mut(), extra) {
        target.extend(more);
    }
    job
}
