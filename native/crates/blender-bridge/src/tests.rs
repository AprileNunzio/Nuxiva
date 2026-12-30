use std::path::PathBuf;
use std::process::Command;

use serde_json::{Value, json};

use crate::{BridgeError, Budget, RENDER_SCRIPT, RenderPlan, Scene, argv};

fn sample() -> Value {
    json!({
        "render": {"width": 64, "height": 48, "samples": 4, "output": "still"},
        "camera": {"location": [6.0, -6.0, 4.0], "target": [0.0, 0.0, 0.5]},
        "objects": [
            {"name": "floor", "shape": "plane", "scale": [5.0, 5.0, 1.0],
             "material": {"color": [0.8, 0.8, 0.8]}},
            {"name": "ball", "shape": "sphere", "location": [0.0, 0.0, 1.0],
             "material": {"color": [0.9, 0.2, 0.1], "roughness": 0.3, "emission": 0.5}}
        ],
        "lights": [{"kind": "sun", "location": [0.0, 0.0, 10.0], "energy": 3.0}]
    })
}

fn parse(value: &Value) -> Result<Scene, BridgeError> {
    Scene::parse(&value.to_string())
}

fn invalid(mutate: impl FnOnce(&mut Value)) -> BridgeError {
    let mut value = sample();
    mutate(&mut value);
    parse(&value).expect_err("must be rejected")
}

#[test]
fn accepts_valid_scene() {
    let scene = parse(&sample()).expect("valid");
    assert_eq!(scene.objects.len(), 2);
    assert_eq!(scene.render.frames(), 1);
    assert_eq!(scene.cost(), 64 * 48 * 4);
}

#[test]
fn rejects_unknown_fields_and_code() {
    assert_eq!(
        invalid(|v| v["objects"][0]["python"] = json!("import os")),
        BridgeError::Malformed
    );
    assert_eq!(
        invalid(|v| v["script"] = json!("x")),
        BridgeError::Malformed
    );
    assert_eq!(
        invalid(|v| v["objects"][0]["shape"] = json!("custom")),
        BridgeError::Malformed
    );
}

#[test]
fn rejects_out_of_range_values() {
    assert_eq!(
        invalid(|v| v["render"]["width"] = json!(10_000)),
        BridgeError::Invalid("render.width")
    );
    assert_eq!(
        invalid(|v| {
            v["render"]["width"] = json!(3840);
            v["render"]["height"] = json!(3840);
        }),
        BridgeError::Invalid("render.pixels")
    );
    assert_eq!(
        invalid(|v| v["render"]["frame_end"] = json!(5)),
        BridgeError::Invalid("render.output")
    );
    assert_eq!(
        invalid(|v| v["objects"][0]["name"] = json!("../../etc")),
        BridgeError::Invalid("object.name")
    );
    assert_eq!(
        invalid(|v| v["objects"][1]["name"] = json!("floor")),
        BridgeError::Invalid("object.name")
    );
    assert_eq!(
        invalid(|v| v["objects"][1]["material"]["color"] = json!([2.0, 0.0, 0.0])),
        BridgeError::Invalid("material.color")
    );
    assert_eq!(
        invalid(|v| v["camera"]["target"] = json!([6.0, -6.0, 4.0])),
        BridgeError::Invalid("camera.target")
    );
    assert_eq!(
        invalid(|v| v["objects"] = json!([])),
        BridgeError::Invalid("objects")
    );
}

#[test]
fn validates_animation() {
    let mut value = sample();
    value["render"]["output"] = json!("frames");
    value["render"]["frame_end"] = json!(3);
    value["objects"][1]["keyframes"] = json!([
        {"frame": 1, "location": [0.0, 0.0, 1.0]},
        {"frame": 3, "location": [0.0, 0.0, 2.0]}
    ]);
    let scene = parse(&value).expect("valid animation");
    let plan = RenderPlan::new(&scene, Budget::default()).expect("plan");
    assert_eq!(
        plan.expected,
        vec!["frame_0001.png", "frame_0002.png", "frame_0003.png"]
    );
    assert_eq!(
        plan.missing(&["frame_0001.png", "frame_0003.png"]),
        vec!["frame_0002.png"]
    );
    value["objects"][1]["keyframes"][1]["frame"] = json!(9);
    assert_eq!(
        parse(&value).expect_err("outside range"),
        BridgeError::Invalid("keyframe.frame")
    );
    value["objects"][1]["keyframes"] = json!([]);
    value["render"]["frame_end"] = json!(1000);
    assert_eq!(
        parse(&value).expect_err("too long"),
        BridgeError::Invalid("render.frames")
    );
}

#[test]
fn enforces_budget() {
    let scene = parse(&sample()).expect("valid");
    let tight = Budget {
        max_cost: 10,
        ..Budget::default()
    };
    assert_eq!(
        RenderPlan::new(&scene, tight).expect_err("over budget"),
        BridgeError::Budget
    );
    let plan = RenderPlan::new(&scene, Budget::default()).expect("plan");
    assert_eq!(plan.expected, vec!["render.png"]);
    assert_eq!(Scene::parse(&plan.scene_json).expect("roundtrip"), scene);
}

#[test]
fn argv_is_hardened() {
    let args = argv("/usr/bin/blender", "/in/main.py", "/in/scene.json", "/out");
    for flag in [
        "--background",
        "--factory-startup",
        "--disable-autoexec",
        "--python-exit-code",
    ] {
        assert!(args.iter().any(|a| a == flag), "{flag}");
    }
    let split = args.iter().position(|a| a == "--").expect("separator");
    assert_eq!(&args[split + 1..], ["/in/scene.json", "/out"]);
}

#[test]
fn script_uses_no_dangerous_modules() {
    for banned in [
        "subprocess",
        "socket",
        "urllib",
        "requests",
        "eval(",
        "exec(",
        "__import__",
        "shutil",
        "ctypes",
        "#",
    ] {
        assert!(!RENDER_SCRIPT.contains(banned), "{banned}");
    }
}

fn animated(output: &str) -> Value {
    let mut value = sample();
    value["render"]["output"] = json!(output);
    value["render"]["frame_end"] = json!(2);
    value["objects"][1]["keyframes"] = json!([
        {"frame": 1, "location": [0.0, 0.0, 1.0], "rotation_deg": [0.0, 0.0, 0.0]},
        {"frame": 2, "location": [0.0, 0.0, 2.0], "scale": [1.5, 1.5, 1.5]}
    ]);
    value
}

fn run_blender(value: &Value, tag: &str) -> Option<(RenderPlan, PathBuf)> {
    let blender = std::env::var("NUXIVA_BLENDER_TEST_BIN").ok()?;
    let scene = parse(value).expect("valid");
    let plan = RenderPlan::new(&scene, Budget::default()).expect("plan");
    let dir = std::env::temp_dir().join(format!("nuxiva-blender-{tag}-{}", std::process::id()));
    let out = dir.join("out");
    std::fs::create_dir_all(&out).expect("dirs");
    let script = dir.join("main.py");
    let scene_path = dir.join("scene.json");
    std::fs::write(&script, RENDER_SCRIPT).expect("script");
    std::fs::write(&scene_path, &plan.scene_json).expect("scene");
    let args = argv(
        &blender,
        script.to_str().expect("utf8"),
        scene_path.to_str().expect("utf8"),
        out.to_str().expect("utf8"),
    );
    let status = Command::new(&args[0])
        .args(&args[1..])
        .output()
        .expect("blender runs");
    assert!(
        status.status.success(),
        "{}",
        String::from_utf8_lossy(&status.stdout)
    );
    let produced: Vec<String> = std::fs::read_dir(&out)
        .expect("out")
        .filter_map(|e| e.ok().and_then(|e| e.file_name().into_string().ok()))
        .collect();
    let names: Vec<&str> = produced.iter().map(String::as_str).collect();
    assert!(plan.missing(&names).is_empty(), "{names:?}");
    Some((plan, dir))
}

#[test]
fn renders_frames_with_real_blender_when_available() {
    let Some((plan, dir)) = run_blender(&animated("frames"), "frames") else {
        return;
    };
    for name in &plan.expected {
        let bytes = std::fs::read(dir.join("out").join(name)).expect("png");
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    }
    std::fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn renders_video_with_real_blender_when_available() {
    let Some((plan, dir)) = run_blender(&animated("video"), "video") else {
        return;
    };
    assert_eq!(plan.expected, vec!["video.mp4"]);
    let bytes = std::fs::read(dir.join("out").join("video.mp4")).expect("mp4");
    assert_eq!(bytes.get(4..8), Some(&b"ftyp"[..]));
    std::fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn execute_reports_missing_blender_as_typed_error() {
    let scene = parse(&sample()).expect("scene");
    let plan = RenderPlan::new(&scene, Budget::default()).expect("plan");
    let work = std::env::temp_dir().join(format!("nuxiva-blender-exec-{}", std::process::id()));
    let result = crate::execute("no-such-blender-binary", &work, &plan);
    assert_eq!(result, Err(BridgeError::Invalid("run")));
    assert!(work.join("scene.json").exists());
}
