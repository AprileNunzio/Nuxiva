use std::fmt::Write;

use blender_bridge::{Keyframe, Light, LightKind, Object, Scene, Shape};

use crate::geometry::{self, Frame, M3, V3, widen};

const FRAME: Frame = Frame::Godot;

fn n(v: f64) -> String {
    format!("{}", geometry::round(v))
}

fn color(c: blender_bridge::Vec3) -> String {
    let c = widen(c);
    format!("Color({}, {}, {}, 1)", n(c[0]), n(c[1]), n(c[2]))
}

fn transform(basis: &M3, origin: V3) -> String {
    let mut parts: Vec<String> = Vec::with_capacity(12);
    for row in basis {
        parts.extend(row.iter().map(|v| n(*v)));
    }
    parts.extend(origin.iter().map(|v| n(*v)));
    format!("Transform3D({})", parts.join(", "))
}

fn mesh(shape: Shape) -> (&'static str, &'static str) {
    match shape {
        Shape::Cube => ("BoxMesh", "size = Vector3(2, 2, 2)\n"),
        Shape::Sphere => (
            "SphereMesh",
            "radius = 1.0\nheight = 2.0\nradial_segments = 48\nrings = 24\n",
        ),
        Shape::Cylinder => (
            "CylinderMesh",
            "top_radius = 1.0\nbottom_radius = 1.0\nheight = 2.0\nradial_segments = 48\n",
        ),
        Shape::Cone => (
            "CylinderMesh",
            "top_radius = 0.0\nbottom_radius = 1.0\nheight = 2.0\nradial_segments = 48\n",
        ),
        Shape::Torus => ("TorusMesh", "inner_radius = 0.75\nouter_radius = 1.25\n"),
        Shape::Plane => ("PlaneMesh", "size = Vector2(2, 2)\n"),
    }
}

fn object_basis(rotation_deg: blender_bridge::Vec3, scale: blender_bridge::Vec3) -> M3 {
    let rotation = geometry::rotation(FRAME, &geometry::euler_xyz(widen(rotation_deg)));
    geometry::scaled(&rotation, geometry::axes(FRAME, widen(scale)))
}

struct Writer {
    resources: String,
    nodes: String,
    count: usize,
}

impl Writer {
    fn resource(&mut self, kind: &str, id: &str, body: &str) {
        self.count = self.count.saturating_add(1);
        let _ = write!(
            self.resources,
            "[sub_resource type=\"{kind}\" id=\"{id}\"]\n{body}\n"
        );
    }

    fn node(&mut self, name: &str, kind: &str, body: &str) {
        let _ = write!(
            self.nodes,
            "[node name=\"{name}\" type=\"{kind}\" parent=\".\"]\n{body}\n"
        );
    }

    fn object(&mut self, index: usize, object: &Object) {
        let (kind, body) = mesh(object.shape);
        let mesh_id = format!("mesh_{index}");
        let mat_id = format!("mat_{index}");
        self.resource(kind, &mesh_id, body);
        let m = &object.material;
        let mut material = format!(
            "albedo_color = {}\nmetallic = {}\nroughness = {}\n",
            color(m.color),
            n(f64::from(m.metallic)),
            n(f64::from(m.roughness))
        );
        if m.emission > 0.0 {
            let _ = write!(
                material,
                "emission_enabled = true\nemission = {}\nemission_energy_multiplier = {}\n",
                color(m.color),
                n(f64::from(m.emission))
            );
        }
        self.resource("StandardMaterial3D", &mat_id, &material);
        let basis = object_basis(object.rotation_deg, object.scale);
        let origin = geometry::point(FRAME, widen(object.location));
        self.node(
            &object.name,
            "MeshInstance3D",
            &format!(
                "transform = {}\nmesh = SubResource(\"{mesh_id}\")\nsurface_material_override/0 = SubResource(\"{mat_id}\")\n",
                transform(&basis, origin)
            ),
        );
    }

    fn light(&mut self, index: usize, light: &Light) {
        let energy = f64::from(light.energy);
        let rotation = geometry::oriented(FRAME, &geometry::euler_xyz(widen(light.rotation_deg)));
        let origin = geometry::point(FRAME, widen(light.location));
        let head = format!(
            "transform = {}\nlight_color = {}\n",
            transform(&rotation, origin),
            color(light.color)
        );
        let (kind, extra) = match light.kind {
            LightKind::Sun => (
                "DirectionalLight3D",
                format!(
                    "light_energy = {}\nshadow_enabled = true\n",
                    n((energy / 3.0).min(16.0))
                ),
            ),
            LightKind::Spot => (
                "SpotLight3D",
                format!(
                    "light_energy = {}\nspot_range = {}\nspot_angle = 22.5\nshadow_enabled = true\n",
                    n((energy / 100.0).min(16.0)),
                    n(reach(energy))
                ),
            ),
            LightKind::Point | LightKind::Area => (
                "OmniLight3D",
                format!(
                    "light_energy = {}\nomni_range = {}\nshadow_enabled = true\n",
                    n((energy / 100.0).min(16.0)),
                    n(reach(energy))
                ),
            ),
        };
        self.node(&format!("light_{index}"), kind, &format!("{head}{extra}"));
    }
}

fn reach(energy: f64) -> f64 {
    (energy.sqrt() * 1.5).clamp(5.0, 4096.0)
}

fn track(out: &mut String, index: usize, kind: &str, node: &str, keys: &[f64]) {
    let values: Vec<String> = keys.iter().map(|v| n(*v)).collect();
    let _ = write!(
        out,
        "tracks/{index}/type = \"{kind}\"\ntracks/{index}/imported = false\ntracks/{index}/enabled = true\ntracks/{index}/path = NodePath(\"{node}\")\ntracks/{index}/interp = 1\ntracks/{index}/loop_wrap = true\ntracks/{index}/keys = PackedFloat32Array({})\n",
        values.join(", ")
    );
}

fn keys(object: &Object, scene: &Scene, pick: impl Fn(&Keyframe) -> Option<Vec<f64>>) -> Vec<f64> {
    let fps = f64::from(scene.render.fps);
    let start = scene.render.frame_start;
    let mut out = Vec::new();
    for key in &object.keyframes {
        if let Some(values) = pick(key) {
            out.push(f64::from(key.frame.saturating_sub(start)) / fps);
            out.push(1.0);
            out.extend(values);
        }
    }
    out
}

fn animation(scene: &Scene) -> Option<String> {
    let mut body = String::new();
    let mut index = 0usize;
    for object in scene.objects.iter().filter(|o| !o.keyframes.is_empty()) {
        let position = keys(object, scene, |k| {
            k.location
                .map(|l| geometry::point(FRAME, widen(l)).to_vec())
        });
        let rotation = keys(object, scene, |k| {
            k.rotation_deg.map(|r| {
                geometry::quaternion(&geometry::rotation(FRAME, &geometry::euler_xyz(widen(r))))
                    .to_vec()
            })
        });
        let scale = keys(object, scene, |k| {
            k.scale.map(|s| geometry::axes(FRAME, widen(s)).to_vec())
        });
        for (kind, values) in [
            ("position_3d", position),
            ("rotation_3d", rotation),
            ("scale_3d", scale),
        ] {
            if !values.is_empty() {
                track(&mut body, index, kind, &object.name, &values);
                index = index.saturating_add(1);
            }
        }
    }
    if index == 0 {
        return None;
    }
    let length = f64::from(scene.render.frames().saturating_sub(1)) / f64::from(scene.render.fps);
    Some(format!(
        "resource_name = \"main\"\nlength = {}\n{body}",
        n(length.max(0.001))
    ))
}

#[must_use]
pub fn tscn(scene: &Scene) -> String {
    let mut w = Writer {
        resources: String::new(),
        nodes: String::new(),
        count: 0,
    };
    w.resource(
        "Environment",
        "env",
        &format!(
            "background_mode = 1\nbackground_color = {c}\nbackground_energy_multiplier = {s}\nambient_light_source = 2\nambient_light_color = {c}\nambient_light_energy = {s}\n",
            c = color(scene.world.color),
            s = n(f64::from(scene.world.strength))
        ),
    );
    w.node(
        "WorldEnvironment",
        "WorldEnvironment",
        "environment = SubResource(\"env\")\n",
    );
    for (index, object) in scene.objects.iter().enumerate() {
        w.object(index, object);
    }
    for (index, light) in scene.lights.iter().enumerate() {
        w.light(index, light);
    }
    let eye = widen(scene.camera.location);
    let camera = geometry::oriented(FRAME, &geometry::look_at(eye, widen(scene.camera.target)));
    let fov = (18.0 / f64::from(scene.camera.lens_mm)).atan().to_degrees() * 2.0;
    w.node(
        "Camera",
        "Camera3D",
        &format!(
            "transform = {}\nkeep_aspect = 0\nfov = {}\ncurrent = true\n",
            transform(&camera, geometry::point(FRAME, eye)),
            n(fov)
        ),
    );
    if let Some(body) = animation(scene) {
        w.resource("Animation", "anim", &body);
        w.resource(
            "AnimationLibrary",
            "lib",
            "_data = {\n&\"main\": SubResource(\"anim\")\n}\n",
        );
        w.node(
            "AnimationPlayer",
            "AnimationPlayer",
            "libraries = {\n&\"\": SubResource(\"lib\")\n}\nautoplay = &\"main\"\n",
        );
    }
    format!(
        "[gd_scene load_steps={} format=3]\n\n{}[node name=\"Scene\" type=\"Node3D\"]\n\n{}",
        w.count.saturating_add(1),
        w.resources,
        w.nodes
    )
}
