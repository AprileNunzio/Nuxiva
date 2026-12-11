mod engines;
mod tools;

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::cad::Drawing;
use crate::geometry::{self, Frame};
use crate::workspace::{Access, GrantSpec, Location, Need, Workspace, split_relative};
use crate::{Config, LinkError, handle};

pub(super) struct Sandbox {
    pub root: PathBuf,
}

impl Sandbox {
    pub fn new(tag: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("nuxiva-app-bridge-{tag}-{}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        fs::create_dir_all(root.join("rw")).expect("rw");
        fs::create_dir_all(root.join("ro")).expect("ro");
        Self { root }
    }

    pub fn config(&self, apps: &Value) -> Config {
        Config::parse(
            &json!({
                "grants": [
                    {"alias": "games", "root": self.root.join("rw"), "access": "read_write"},
                    {"alias": "assets", "root": self.root.join("ro"), "access": "read"}
                ],
                "apps": apps
            })
            .to_string(),
        )
        .expect("config")
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.root));
    }
}

pub(super) fn scene() -> Value {
    json!({
        "render": {"width": 64, "height": 48, "samples": 4, "output": "video", "frame_start": 1, "frame_end": 25, "fps": 24},
        "camera": {"location": [6.0, -6.0, 4.0], "target": [0.0, 0.0, 0.5]},
        "objects": [
            {"name": "floor", "shape": "plane", "scale": [5.0, 5.0, 1.0], "material": {"color": [0.8, 0.8, 0.8]}},
            {"name": "box", "shape": "cube", "location": [1.0, 2.0, 3.0], "rotation_deg": [0.0, 0.0, 90.0],
             "scale": [1.0, 2.0, 3.0], "material": {"color": [0.2, 0.4, 0.9]},
             "keyframes": [{"frame": 1, "location": [1.0, 2.0, 3.0], "rotation_deg": [0.0, 0.0, 0.0]},
                           {"frame": 25, "location": [1.0, 2.0, 5.0], "rotation_deg": [0.0, 0.0, 90.0]}]}
        ],
        "lights": [{"kind": "sun", "location": [0.0, 0.0, 10.0], "rotation_deg": [45.0, 0.0, 0.0], "energy": 3.0}]
    })
}

fn location(path: &str) -> Location {
    Location {
        grant: "games".to_owned(),
        path: path.to_owned(),
    }
}

fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 1e-6)
}

#[test]
fn rejects_hostile_relative_paths() {
    for bad in [
        "",
        "../x",
        "a/../b",
        "/etc/passwd",
        "a\\b",
        "C:/x",
        "CON",
        "nul.txt",
        "a/LPT1.png",
        "x.",
        " x",
        "a//b",
        "a/./b",
        "file:stream",
        "\u{202e}gnp.exe",
        "a\u{0}b",
    ] {
        assert!(split_relative(bad).is_err(), "{bad:?} must be rejected");
    }
    assert!(split_relative(&"a/".repeat(20)).is_err());
    assert_eq!(
        split_relative("Assets/Città/scena 1.unity")
            .expect("ok")
            .len(),
        3
    );
}

#[test]
fn enforces_grants_and_access() {
    let sandbox = Sandbox::new("grants");
    let ws = Workspace::new(vec![
        GrantSpec {
            alias: "games".into(),
            root: sandbox.root.join("rw"),
            access: Access::ReadWrite,
        },
        GrantSpec {
            alias: "assets".into(),
            root: sandbox.root.join("ro"),
            access: Access::Read,
        },
    ])
    .expect("workspace");
    assert!(ws.resolve(&location("demo/a.tscn"), Need::Write).is_ok());
    let ro = Location {
        grant: "assets".into(),
        path: "x.png".into(),
    };
    assert_eq!(
        ws.resolve(&ro, Need::Write),
        Err(LinkError::Denied("read_only"))
    );
    assert!(ws.resolve(&ro, Need::Read).is_ok());
    let unknown = Location {
        grant: "home".into(),
        path: "x".into(),
    };
    assert_eq!(
        ws.resolve(&unknown, Need::Read),
        Err(LinkError::Denied("grant"))
    );
    let dup = Workspace::new(vec![
        GrantSpec {
            alias: "a".into(),
            root: sandbox.root.join("rw"),
            access: Access::Read,
        },
        GrantSpec {
            alias: "a".into(),
            root: sandbox.root.join("ro"),
            access: Access::Read,
        },
    ]);
    assert!(dup.is_err());
    let shallow = Workspace::new(vec![GrantSpec {
        alias: "root".into(),
        root: PathBuf::from("/tmp"),
        access: Access::Read,
    }]);
    assert!(shallow.is_err());
}

#[cfg(unix)]
#[test]
fn refuses_symlink_escape() {
    let sandbox = Sandbox::new("link");
    std::os::unix::fs::symlink("/etc", sandbox.root.join("rw").join("out")).expect("link");
    let ws = Workspace::new(vec![GrantSpec {
        alias: "games".into(),
        root: sandbox.root.join("rw"),
        access: Access::ReadWrite,
    }])
    .expect("ws");
    assert_eq!(
        ws.resolve(&location("out/passwd"), Need::Read),
        Err(LinkError::Denied("symlink"))
    );
    let linked_root = Workspace::new(vec![GrantSpec {
        alias: "x".into(),
        root: sandbox.root.join("rw").join("out"),
        access: Access::Read,
    }]);
    assert!(linked_root.is_err());
}

#[test]
fn validates_app_executables() {
    let sandbox = Sandbox::new("exe");
    let fake = sandbox.root.join("godot.exe");
    fs::write(&fake, b"x").expect("fake");
    let shell = sandbox.root.join("sh");
    fs::write(&shell, b"x").expect("shell");
    let base = |exe: &Path, app: &str| {
        Config::parse(&json!({"grants": [], "apps": {app: {"exe": exe}}}).to_string())
    };
    assert!(base(&fake, "godot").is_ok());
    assert_eq!(
        base(&fake, "unity").err(),
        Some(LinkError::Invalid("app.exe"))
    );
    assert_eq!(
        base(&shell, "godot").err(),
        Some(LinkError::Invalid("app.exe"))
    );
    assert_eq!(
        base(Path::new("godot"), "godot").err(),
        Some(LinkError::Invalid("app.exe"))
    );
    let port =
        Config::parse(&json!({"grants": [], "apps": {"archicad": {"port": 8080}}}).to_string());
    assert_eq!(port.err(), Some(LinkError::Invalid("app.port")));
    assert!(Config::parse(r#"{"grants": [], "extra": 1}"#).is_err());
}

#[test]
fn converts_frames_like_godot_does() {
    let rotation = geometry::rotation(Frame::Godot, &geometry::euler_xyz([0.0, 0.0, 90.0]));
    let basis = geometry::scaled(&rotation, geometry::axes(Frame::Godot, [1.0, 2.0, 3.0]));
    assert!(close(geometry::column(&basis, 0), [0.0, 0.0, -1.0]));
    assert!(close(geometry::column(&basis, 1), [0.0, 3.0, 0.0]));
    assert!(close(geometry::column(&basis, 2), [2.0, 0.0, 0.0]));
    assert!(close(
        geometry::point(Frame::Godot, [1.0, 2.0, 3.0]),
        [1.0, 3.0, -2.0]
    ));
    assert!(close(
        geometry::point(Frame::Unreal, [1.0, 2.0, 3.0]),
        [100.0, -200.0, 300.0]
    ));
    assert!(close(
        geometry::point(Frame::Unity, [1.0, 2.0, 3.0]),
        [1.0, 3.0, 2.0]
    ));
    let camera = geometry::oriented(
        Frame::Godot,
        &geometry::look_at([0.0, -5.0, 0.0], [0.0, 0.0, 0.0]),
    );
    assert!(close(
        geometry::column(&camera, 2).map(|c| -c),
        [0.0, 0.0, -1.0]
    ));
    assert!(close(geometry::column(&camera, 1), [0.0, 1.0, 0.0]));
    let q = geometry::quaternion(&geometry::euler_xyz([0.0, 0.0, 180.0]));
    assert!((q[2].abs() - 1.0).abs() < 1e-9);
}

fn drawing() -> Value {
    json!({
        "units": "millimeters",
        "layers": [{"name": "WALLS", "color": 1}, {"name": "TEXT"}],
        "entities": [
            {"type": "line", "layer": "WALLS", "from": [0.0, 0.0], "to": [5000.0, 0.0]},
            {"type": "polyline", "layer": "WALLS", "points": [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], "closed": true},
            {"type": "circle", "layer": "WALLS", "center": [1.0, 1.0], "radius": 0.5},
            {"type": "arc", "layer": "WALLS", "center": [1.0, 1.0], "radius": 2.0, "start_deg": 0.0, "end_deg": 90.0},
            {"type": "text", "layer": "TEXT", "at": [0.0, -500.0], "height": 250.0, "value": "Cucina è qui"}
        ]
    })
}

#[test]
fn writes_dxf_and_rejects_bad_drawings() {
    let d: Drawing = serde_json::from_value(drawing()).expect("drawing");
    let dxf = d.to_dxf().expect("dxf");
    for needle in [
        "AC1009",
        "$INSUNITS\r\n70\r\n4",
        "LINE\r\n8\r\nWALLS",
        "POLYLINE",
        "SEQEND",
        "CIRCLE",
        "ARC",
        "Cucina \\U+00E8 qui",
        "EOF",
    ] {
        assert!(dxf.contains(needle), "missing {needle}");
    }
    let bad = |mutate: fn(&mut Value)| {
        let mut v = drawing();
        mutate(&mut v);
        serde_json::from_value::<Drawing>(v)
            .map_err(|_| LinkError::Malformed)
            .and_then(|d| d.validate())
    };
    assert_eq!(
        bad(|v| v["entities"][4]["value"] = json!("a\nb")),
        Err(LinkError::Invalid("cad.text"))
    );
    assert_eq!(
        bad(|v| v["entities"][0]["layer"] = json!("NOPE")),
        Err(LinkError::Invalid("cad.layer_missing"))
    );
    assert_eq!(
        bad(|v| v["entities"][2]["radius"] = json!(-1.0)),
        Err(LinkError::Invalid("cad.circle"))
    );
    assert_eq!(
        bad(|v| v["layers"][1]["name"] = json!("walls")),
        Err(LinkError::Invalid("cad.layer"))
    );
    assert_eq!(
        bad(|v| v["entities"][0]["code"] = json!("(command)")),
        Err(LinkError::Malformed)
    );
}

#[test]
fn plans_without_touching_disk_and_runs_writes() {
    let sandbox = Sandbox::new("plan");
    let config = sandbox.config(&json!({}));
    let request = |mode: &str| {
        json!({"app": "autocad", "project": {"grant": "games", "path": "casa"}, "mode": mode,
        "op": {"op": "drawing", "path": "piante/piano.dxf", "drawing": drawing()}})
        .to_string()
    };
    let planned = handle(&config, &request("plan")).expect("plan");
    assert_eq!(
        planned["plan"]["writes"][0]["size"]
            .as_u64()
            .map(|s| s > 100),
        Some(true)
    );
    assert!(!sandbox.root.join("rw/casa").exists());
    let ran = handle(&config, &request("run")).expect("run");
    assert_eq!(ran["status"], "success");
    assert!(sandbox.root.join("rw/casa/piante/piano.dxf").is_file());
    let traversal = json!({"app": "autocad", "project": {"grant": "games", "path": "casa"},
        "op": {"op": "drawing", "path": "../../escape.dxf", "drawing": drawing()}})
    .to_string();
    assert_eq!(
        handle(&config, &traversal).err(),
        Some(LinkError::Invalid("path.component"))
    );
    let wrong_ext = json!({"app": "autocad", "project": {"grant": "games", "path": "casa"},
        "op": {"op": "drawing", "path": "run.bat", "drawing": drawing()}})
    .to_string();
    assert_eq!(
        handle(&config, &wrong_ext).err(),
        Some(LinkError::Invalid("path.extension"))
    );
    let read_only = json!({"app": "autocad", "project": {"grant": "assets", "path": "casa"},
        "op": {"op": "drawing", "path": "a.dxf", "drawing": drawing()}})
    .to_string();
    assert_eq!(
        handle(&config, &read_only).err(),
        Some(LinkError::Denied("read_only"))
    );
    let unsupported = json!({"app": "autocad", "project": {"grant": "games", "path": "casa"}, "op": {"op": "inspect", "path": "a.dxf"}}).to_string();
    assert_eq!(
        handle(&config, &unsupported).err(),
        Some(LinkError::Unsupported("op"))
    );
    assert_eq!(
        handle(&config, "{\"app\": \"photoshop\"}").err(),
        Some(LinkError::Malformed)
    );
}

#[test]
fn archicad_queries_are_a_closed_set() {
    let sandbox = Sandbox::new("archicad");
    let config = sandbox.config(&json!({"archicad": {"port": 19723}}));
    let ok = json!({"app": "archicad", "project": {"grant": "assets", "path": "x"},
        "op": {"op": "query", "query": {"command": "elements_by_type", "element_type": "Wall"}}})
    .to_string();
    let plan = handle(&config, &ok).expect("plan");
    let body: Value =
        serde_json::from_str(plan["plan"]["call"]["body"].as_str().expect("body")).expect("json");
    assert_eq!(
        body,
        json!({"command": "API.GetElementsByType", "parameters": {"elementType": "Wall"}})
    );
    assert_eq!(plan["plan"]["call"]["port"], 19723);
    let free = json!({"app": "archicad", "project": {"grant": "assets", "path": "x"},
        "op": {"op": "query", "query": {"command": "API.DeleteElements"}}})
    .to_string();
    assert_eq!(handle(&config, &free).err(), Some(LinkError::Malformed));
}
