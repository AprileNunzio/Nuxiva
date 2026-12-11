use std::fs;

use serde_json::{Value, json};

use super::{Sandbox, scene};
use crate::connectors::unreal::game_path;
use crate::{LinkError, handle};

fn godot_ready(sandbox: &Sandbox) -> crate::Config {
    let exe = sandbox.root.join("godot.x86_64");
    fs::write(&exe, b"x").expect("fake");
    sandbox.config(&json!({"godot": {"exe": exe}}))
}

#[test]
fn godot_scene_text_is_complete() {
    let sandbox = Sandbox::new("godot");
    let config = godot_ready(&sandbox);
    let create = json!({"app": "godot", "project": {"grant": "games", "path": "demo"}, "mode": "run", "op": {"op": "create_project", "name": "Demo"}});
    assert_eq!(
        handle(&config, &create.to_string()).expect("create")["status"],
        "success"
    );
    assert_eq!(
        handle(&config, &create.to_string()).err(),
        Some(LinkError::Invalid("project.exists"))
    );
    let build = json!({"app": "godot", "project": {"grant": "games", "path": "demo"}, "mode": "run",
        "op": {"op": "build_scene", "path": "scenes/main.tscn", "scene": scene()}});
    assert_eq!(
        handle(&config, &build.to_string()).expect("build")["status"],
        "success"
    );
    let text = fs::read_to_string(sandbox.root.join("rw/demo/scenes/main.tscn")).expect("tscn");
    for needle in [
        "[gd_scene load_steps=",
        "[node name=\"box\" type=\"MeshInstance3D\" parent=\".\"]",
        "transform = Transform3D(0, 0, 2, 0, 3, 0, -1, 0, 0, 1, 3, -2)",
        "type=\"PlaneMesh\"",
        "type=\"DirectionalLight3D\"",
        "tracks/0/type = \"position_3d\"",
        "autoplay = &\"main\"",
        "keep_aspect = 0",
    ] {
        assert!(text.contains(needle), "missing {needle}\n{text}");
    }
    let dots = json!({"app": "godot", "project": {"grant": "games", "path": "demo"},
        "op": {"op": "build_scene", "path": "scenes/x.tscn", "scene": scene(), "dots": true}});
    assert_eq!(
        handle(&config, &dots.to_string()).err(),
        Some(LinkError::Invalid("godot.dots"))
    );
    let inspect = json!({"app": "godot", "project": {"grant": "games", "path": "demo"}, "op": {"op": "inspect", "path": "scenes/main.tscn"}});
    let plan = handle(&config, &inspect.to_string()).expect("plan");
    let args = &plan["plan"]["run"]["args"];
    assert_eq!(args[0]["plain"], "--headless");
    assert_eq!(
        args.as_array()
            .and_then(|a| a.last())
            .map(|a| a["plain"].clone()),
        Some(json!("res://scenes/main.tscn"))
    );
}

#[test]
fn unity_job_converts_and_installs_bridge() {
    let sandbox = Sandbox::new("unity");
    let exe = sandbox.root.join("Unity.exe");
    fs::write(&exe, b"x").expect("fake");
    let config = sandbox.config(&json!({"unity": {"exe": exe}}));
    let project = sandbox.root.join("rw/game");
    let build = json!({"app": "unity", "project": {"grant": "games", "path": "game"},
        "op": {"op": "build_scene", "path": "Assets/Scenes/Main.unity", "scene": scene(), "dots": true}});
    assert_eq!(
        handle(&config, &build.to_string()).err(),
        Some(LinkError::Missing("unity.project"))
    );
    fs::create_dir_all(project.join("Assets")).expect("assets");
    fs::create_dir_all(project.join("ProjectSettings")).expect("settings");
    let plan = handle(&config, &build.to_string()).expect("plan");
    let writes: Vec<String> = plan["plan"]["writes"]
        .as_array()
        .expect("writes")
        .iter()
        .map(|w| w["path"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert!(writes.iter().any(|w| w.ends_with("NuxivaBridge.cs")));
    assert!(writes.iter().any(|w| w.ends_with("job.json")));
    assert_eq!(
        plan["plan"]["run"]["env"]["NUXIVA_JOB"]
            .as_str()
            .map(|p| p.ends_with("job.json")),
        Some(true)
    );
    let ran = handle(
        &config,
        &json!({"app": "unity", "project": {"grant": "games", "path": "game"}, "mode": "plan",
        "op": {"op": "build_scene", "path": "Assets/Nuxiva/Evil.unity", "scene": scene()}})
        .to_string(),
    );
    assert_eq!(ran.err(), Some(LinkError::Invalid("unity.assets_path")));
    let job = crate::connectors::job::scene_job(
        crate::geometry::Frame::Unity,
        &serde_json::from_value(scene()).expect("scene"),
        "Assets/S.unity",
        true,
    )
    .expect("job");
    let floor = &job["objects"][0];
    assert_eq!(floor["scale"], json!([1.0, 1.0, 1.0]));
    let boxed = &job["objects"][1];
    assert_eq!(boxed["position"], json!([1.0, 3.0, 2.0]));
    assert_eq!(boxed["velocity"], json!([0.0, 2.0, 0.0]));
    assert_eq!(boxed["spin"], json!(-90.0));
    let mut torus = scene();
    torus["objects"][0]["shape"] = json!("torus");
    let torus_scene = serde_json::from_value(torus).expect("scene");
    assert_eq!(
        crate::connectors::job::scene_job(
            crate::geometry::Frame::Unity,
            &torus_scene,
            "Assets/S.unity",
            false
        )
        .err(),
        Some(LinkError::Unsupported("shape"))
    );
}

#[test]
fn unreal_paths_and_script_argument() {
    assert_eq!(
        game_path("Content/Maps/Demo.umap", Some("umap")),
        Ok("/Game/Maps/Demo".to_owned())
    );
    assert_eq!(
        game_path("Content/Props", None),
        Ok("/Game/Props".to_owned())
    );
    assert!(game_path("Config/DefaultEngine.umap", Some("umap")).is_err());
    assert!(game_path("Content/Maps/Bad Name.umap", Some("umap")).is_err());
    let sandbox = Sandbox::new("unreal");
    let exe = sandbox.root.join("UnrealEditor-Cmd.exe");
    fs::write(&exe, b"x").expect("fake");
    let config = sandbox.config(&json!({"unreal": {"exe": exe}}));
    fs::create_dir_all(sandbox.root.join("rw/shooter")).expect("dir");
    fs::write(sandbox.root.join("rw/shooter/Shooter.uproject"), b"{}").expect("uproject");
    let plan = handle(
        &config,
        &json!({"app": "unreal", "project": {"grant": "games", "path": "shooter"},
        "op": {"op": "build_scene", "path": "Content/Maps/Demo.umap", "scene": scene()}})
        .to_string(),
    )
    .expect("plan");
    let args = plan["plan"]["run"]["args"]
        .as_array()
        .expect("args")
        .clone();
    assert!(args.iter().any(|a| a["keyed"]["key"] == "-script"));
    assert!(args.iter().any(|a| a["plain"] == "-NullRHI"));
}

#[cfg(unix)]
#[test]
fn runner_caps_time_and_parses_marker() {
    use std::collections::BTreeMap;
    use std::time::Instant;

    use crate::plan::{Arg, Invocation};
    use crate::runner::{marked, spawn};

    let run = |args: &[&str], timeout: u64| Invocation {
        program: "/bin/sh".into(),
        args: args.iter().map(|a| Arg::Plain((*a).to_owned())).collect(),
        cwd: std::env::temp_dir(),
        env: BTreeMap::new(),
        timeout_seconds: timeout,
    };
    let outcome = spawn(&run(
        &[
            "-c",
            "echo noise; echo 'NUXIVA_RESULT {\"ok\": true}'; echo $HOME",
        ],
        5,
    ))
    .expect("spawn");
    assert_eq!(outcome.code, 0);
    assert_eq!(marked(&outcome.stdout), Some(json!({"ok": true})));
    assert!(
        !outcome.stdout.contains("/root"),
        "environment must be cleared"
    );
    let start = Instant::now();
    assert_eq!(
        spawn(&run(&["-c", "sleep 30"], 1)).err(),
        Some(LinkError::Timeout)
    );
    assert!(start.elapsed().as_secs() < 10);
    let flood = spawn(&run(
        &["-c", "head -c 5000000 /dev/zero | tr '\\0' 'a'"],
        10,
    ))
    .expect("flood");
    assert!(flood.stdout.len() <= 1 << 20);
}

#[test]
fn real_godot_round_trip_when_available() {
    let Some(exe) = std::env::var_os("NUXIVA_TEST_GODOT") else {
        return;
    };
    let sandbox = Sandbox::new("realgodot");
    let config =
        sandbox.config(&json!({"godot": {"exe": exe.to_string_lossy(), "timeout_seconds": 120}}));
    let send = |op: Value| {
        handle(&config, &json!({"app": "godot", "project": {"grant": "games", "path": "demo"}, "mode": "run", "op": op}).to_string()).expect("request")
    };
    assert_eq!(
        send(json!({"op": "create_project", "name": "Demo"}))["status"],
        "success"
    );
    assert_eq!(
        send(json!({"op": "build_scene", "path": "main.tscn", "scene": scene()}))["status"],
        "success"
    );
    let report = send(json!({"op": "inspect", "path": "main.tscn"}));
    assert_eq!(report["status"], "success", "{report}");
    let nodes = report["result"]["nodes"].as_array().expect("nodes");
    let boxed = nodes.iter().find(|n| n["path"] == "box").expect("box");
    assert_eq!(
        boxed["basis_columns"],
        json!([[0.0, 0.0, -1.0], [0.0, 3.0, 0.0], [2.0, 0.0, 0.0]])
    );
    assert_eq!(boxed["origin"], json!([1.0, 3.0, -2.0]));
    assert!(nodes.iter().any(|n| n["type"] == "AnimationPlayer"));
}
