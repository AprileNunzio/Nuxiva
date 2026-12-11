use std::fs;

use serde_json::{Value, json};

use super::Sandbox;
use crate::media::{Clip, MediaPreset};
use crate::part::Part;
use crate::{LinkError, handle};

fn part() -> Value {
    json!({
        "solids": [
            {"name": "Plate", "shape": {"type": "box", "length": 80.0, "width": 40.0, "height": 10.0}},
            {"name": "Hole", "shape": {"type": "cylinder", "radius": 6.0, "height": 30.0}, "position": [20.0, 20.0, -10.0]}
        ],
        "booleans": [{"name": "Drilled", "kind": "cut", "base": "Plate", "tool": "Hole"}]
    })
}

fn tools(sandbox: &Sandbox) -> crate::Config {
    for name in ["ffmpeg", "krita", "freecadcmd"] {
        fs::write(sandbox.root.join(name), b"x").expect("fake");
    }
    fs::write(sandbox.root.join("ro/clip.mp4"), b"x").expect("clip");
    fs::write(sandbox.root.join("ro/art.kra"), b"x").expect("art");
    fs::write(sandbox.root.join("ro/run.sh"), b"x").expect("script");
    sandbox.config(&json!({
        "ffmpeg": {"exe": sandbox.root.join("ffmpeg")},
        "krita": {"exe": sandbox.root.join("krita")},
        "freecad": {"exe": sandbox.root.join("freecadcmd")}
    }))
}

#[test]
fn media_arguments_are_fixed_and_local_only() {
    let clip = Clip {
        preset: MediaPreset::Mp4H264,
        start_seconds: Some(1.5),
        duration_seconds: Some(2.0),
        width: Some(640),
    };
    clip.validate().expect("valid");
    let args = clip.args("/in/a.mp4", "/out/b.mp4");
    let joined = args.join(" ");
    assert!(joined.contains("-protocol_whitelist file -i file:/in/a.mp4"));
    assert!(joined.contains("-ss 1.500"));
    assert!(joined.contains("scale=640:-2"));
    assert_eq!(args.last().map(String::as_str), Some("file:/out/b.mp4"));
    assert!(args.contains(&"-n".to_owned()));
    let bad = |c: Clip| c.validate().err();
    assert_eq!(
        bad(Clip {
            width: Some(641),
            ..clip.clone()
        }),
        Some(LinkError::Invalid("media.width"))
    );
    assert_eq!(
        bad(Clip {
            duration_seconds: Some(0.0),
            ..clip.clone()
        }),
        Some(LinkError::Invalid("media.duration"))
    );
    assert_eq!(
        bad(Clip {
            start_seconds: Some(f64::NAN),
            ..clip.clone()
        }),
        Some(LinkError::Invalid("media.start"))
    );
    assert_eq!(
        bad(Clip {
            preset: MediaPreset::Mp3,
            ..clip
        }),
        Some(LinkError::Invalid("media.width"))
    );
    assert!(
        serde_json::from_value::<Clip>(
            json!({"preset": "mp4_h264", "filter": "movie=/etc/passwd"})
        )
        .is_err()
    );
}

#[test]
fn part_validation_rejects_bad_geometry() {
    serde_json::from_value::<Part>(part())
        .expect("part")
        .validate()
        .expect("valid");
    let bad = |mutate: fn(&mut Value)| {
        let mut v = part();
        mutate(&mut v);
        serde_json::from_value::<Part>(v)
            .map_err(|_| LinkError::Malformed)
            .and_then(|p| p.validate())
    };
    assert_eq!(
        bad(|v| v["solids"][0]["shape"]["length"] = json!(-1.0)),
        Err(LinkError::Invalid("part.shape"))
    );
    assert_eq!(
        bad(|v| v["solids"][1]["name"] = json!("Plate")),
        Err(LinkError::Invalid("part.name"))
    );
    assert_eq!(
        bad(|v| v["solids"][1]["name"] = json!("1x")),
        Err(LinkError::Invalid("part.name"))
    );
    assert_eq!(
        bad(|v| v["booleans"][0]["tool"] = json!("Ghost")),
        Err(LinkError::Invalid("part.boolean"))
    );
    assert_eq!(
        bad(|v| v["solids"][0]["shape"]["type"] = json!("script")),
        Err(LinkError::Malformed)
    );
    assert_eq!(
        bad(
            |v| v["booleans"] = json!([{"name": "A", "kind": "cut", "base": "Plate", "tool": "Hole"}, {"name": "B", "kind": "fuse", "base": "Plate", "tool": "A"}])
        ),
        Err(LinkError::Invalid("part.boolean_reuse"))
    );
}

#[test]
fn plans_for_ffmpeg_krita_and_freecad() {
    let sandbox = Sandbox::new("tools");
    let config = tools(&sandbox);
    let send = |app: &str, op: Value| {
        handle(
            &config,
            &json!({"app": app, "project": {"grant": "games", "path": "p"}, "op": op}).to_string(),
        )
    };
    let media = send("ffmpeg", json!({"op": "media", "source": {"grant": "assets", "path": "clip.mp4"}, "output": "out/a.gif", "clip": {"preset": "gif"}})).expect("media");
    assert_eq!(
        media["plan"]["expect"][0]
            .as_str()
            .map(|p| p.ends_with("out/a.gif")),
        Some(true)
    );
    assert_eq!(
        send("ffmpeg", json!({"op": "media", "source": {"grant": "assets", "path": "run.sh"}, "output": "a.mp4", "clip": {"preset": "mp4_h264"}})).err(),
        Some(LinkError::Invalid("media.source_extension"))
    );
    assert_eq!(
        send("ffmpeg", json!({"op": "media", "source": {"grant": "assets", "path": "clip.mp4"}, "output": "a.exe", "clip": {"preset": "mp4_h264"}})).err(),
        Some(LinkError::Invalid("path.extension"))
    );
    let krita = send("krita", json!({"op": "convert", "source": {"grant": "assets", "path": "art.kra"}, "output": "art.png"})).expect("krita");
    assert_eq!(krita["plan"]["run"]["args"][1]["plain"], "--export");
    let model = send(
        "freecad",
        json!({"op": "model", "path": "a.FCStd", "part": part(), "exports": ["a.step", "a.stl"]}),
    )
    .expect("model");
    assert_eq!(model["plan"]["expect"].as_array().map(Vec::len), Some(3));
    assert_eq!(
        send(
            "freecad",
            json!({"op": "model", "path": "a.FCStd", "part": part(), "exports": ["a.py"]})
        )
        .err(),
        Some(LinkError::Invalid("path.extension"))
    );
    assert_eq!(
        send("freecad", json!({"op": "probe"})).err(),
        Some(LinkError::Unsupported("op"))
    );
}

#[test]
fn real_ffmpeg_and_freecad_when_available() {
    let sandbox = Sandbox::new("realtools");
    let mut apps = serde_json::Map::new();
    if let Some(exe) = std::env::var_os("NUXIVA_TEST_FFMPEG") {
        apps.insert("ffmpeg".into(), json!({"exe": exe.to_string_lossy()}));
    }
    if let Some(exe) = std::env::var_os("NUXIVA_TEST_FREECAD") {
        apps.insert(
            "freecad".into(),
            json!({"exe": exe.to_string_lossy(), "timeout_seconds": 180}),
        );
    }
    if apps.is_empty() {
        return;
    }
    let config = sandbox.config(&Value::Object(apps.clone()));
    let send = |app: &str, op: Value| {
        handle(&config, &json!({"app": app, "project": {"grant": "games", "path": "p"}, "mode": "run", "op": op}).to_string()).expect("run")
    };
    if apps.contains_key("freecad") {
        let report = send(
            "freecad",
            json!({"op": "model", "path": "a.FCStd", "part": part(), "exports": ["out/a.step"]}),
        );
        assert_eq!(report["status"], "success", "{report}");
        let drilled = report["result"]["objects"]
            .as_array()
            .and_then(|o| o.iter().find(|x| x["name"] == "Drilled").cloned())
            .expect("drilled");
        let volume = drilled["volume_mm3"].as_f64().expect("volume");
        assert!((volume - (32_000.0 - std::f64::consts::PI * 36.0 * 10.0)).abs() < 0.01);
    }
    if apps.contains_key("ffmpeg") {
        let report = send("ffmpeg", json!({"op": "probe"}));
        assert_eq!(report["status"], "success", "{report}");
    }
}
