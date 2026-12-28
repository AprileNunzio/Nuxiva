use std::fs;
use std::path::PathBuf;

use nuxiva_nvr_calibrate::{CameraPlan, ModelClass, Provider};
use nuxiva_nvr_event::NoticeKind;
use nuxiva_nvr_store::KeyRing;

use crate::events_out::EventsOut;
use crate::keys::{ensure_day, load_ring, master, save_ring};
use crate::pipeline::{GRID_H, GRID_W, Pipeline};
use crate::{grab, probe, settings_io};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argo-{name}-{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    dir
}

fn plan() -> CameraPlan {
    CameraPlan {
        id: "cam1".to_owned(),
        record: true,
        analysis: false,
        provider: Provider::None,
        model: ModelClass::Light,
        analysis_fps: 0,
        reason: "test".to_owned(),
    }
}

fn frame(base: u8, patch: Option<u8>) -> Vec<u8> {
    let mut f = vec![base; GRID_W.saturating_mul(GRID_H)];
    if let Some(v) = patch {
        for row in 5..15usize {
            for col in 10..30usize {
                if let Some(c) = f.get_mut(row.saturating_mul(GRID_W).saturating_add(col)) {
                    *c = v;
                }
            }
        }
    }
    f
}

#[test]
fn pipeline_turns_motion_into_event_lifecycle() {
    let mut p = Pipeline::new("cam1", &plan(), Vec::new(), None).unwrap_or_else(|_| unreachable!());
    let mut kinds = Vec::new();
    let _ = p.step_grid(&frame(90, None), None, 0);
    for i in 1..8u64 {
        let n = p
            .step_grid(&frame(90, Some(220)), None, i.saturating_mul(500))
            .unwrap_or_default();
        kinds.extend(n.into_iter().map(|x| x.kind));
    }
    for i in 8..30u64 {
        let n = p
            .step_grid(&frame(90, None), None, i.saturating_mul(500))
            .unwrap_or_default();
        kinds.extend(n.into_iter().map(|x| x.kind));
    }
    assert_eq!(kinds.first(), Some(&NoticeKind::New));
    assert_eq!(kinds.last(), Some(&NoticeKind::End));
}

#[test]
fn quiet_scene_produces_no_events() {
    let mut p = Pipeline::new("cam1", &plan(), Vec::new(), None).unwrap_or_else(|_| unreachable!());
    for i in 0..20u64 {
        assert!(
            p.step_grid(&frame(90, None), None, i.saturating_mul(500))
                .unwrap_or_default()
                .is_empty()
        );
    }
}

#[test]
fn wrong_frame_size_is_an_error() {
    let mut p = Pipeline::new("cam1", &plan(), Vec::new(), None).unwrap_or_else(|_| unreachable!());
    assert!(p.step_grid(&[1, 2, 3], None, 0).is_err());
}

#[test]
fn settings_round_trip_on_disk_with_private_key() {
    let dir = temp("settings");
    let key = master(&dir.join("master.key")).unwrap_or_else(|_| unreachable!());
    let again = master(&dir.join("master.key")).unwrap_or_else(|_| unreachable!());
    assert_eq!(*key, *again);
    let mut s =
        settings_io::load(&dir.join("s.bin"), &key, "/var/nvr").unwrap_or_else(|_| unreachable!());
    s.mode = "saver".to_owned();
    assert!(settings_io::save(&dir.join("s.bin"), &s, &key).is_ok());
    let back =
        settings_io::load(&dir.join("s.bin"), &key, "/var/nvr").unwrap_or_else(|_| unreachable!());
    assert_eq!(back.mode, "saver");
    assert!(settings_io::load(&dir.join("s.bin"), &[1u8; 32], "/var/nvr").is_err());
}

#[test]
fn keyring_persists_sealed_and_rejects_wrong_master() {
    let dir = temp("ring");
    let mut ring = KeyRing::new();
    assert_eq!(ensure_day(&mut ring, "2026-12-28"), Ok(true));
    assert_eq!(ensure_day(&mut ring, "2026-12-28"), Ok(false));
    assert!(save_ring(&dir.join("k.json"), &ring, &[3u8; 32]).is_ok());
    let loaded = load_ring(&dir.join("k.json"), &[3u8; 32]).unwrap_or_default();
    assert_eq!(loaded.key("2026-12-28").ok(), ring.key("2026-12-28").ok());
    assert!(load_ring(&dir.join("k.json"), &[4u8; 32]).is_err());
    let raw = fs::read_to_string(dir.join("k.json")).unwrap_or_default();
    assert!(!raw.contains("2026-12-28\":\"["));
}

#[test]
fn events_out_is_bounded_and_validates_camera() {
    let dir = temp("events");
    let mut out = EventsOut::new(dir.join("events.json"));
    for i in 0..600u64 {
        assert!(out.record("cam1", 1_000_000 + i, 1_000_600).is_ok());
    }
    assert!(out.record("../x", 1, 1).is_err());
    let text = fs::read_to_string(dir.join("events.json")).unwrap_or_default();
    let map: std::collections::BTreeMap<String, Vec<u64>> =
        serde_json::from_str(&text).unwrap_or_default();
    assert_eq!(map.get("cam1").map(Vec::len), Some(500));
}

#[test]
fn ffmpeg_argv_is_validated() {
    assert!(grab::argv("rtsp://10.0.0.5/stream", 5, false).is_ok());
    assert!(grab::argv("-i /etc/passwd", 5, false).is_err());
    assert!(grab::argv("http://x/y", 5, false).is_err());
    assert!(grab::argv("rtsp://a b", 5, false).is_err());
}

#[test]
fn probe_returns_plausible_sheet() {
    let dir = temp("probe");
    let sheet = probe::measure(&dir);
    assert!(sheet.cpu_cores >= 1);
    assert!(sheet.validate().is_ok());
}

#[test]
fn admin_patch_validates_and_persists() {
    let dir = temp("admin");
    let shown = crate::admin::show(&dir).unwrap_or_default();
    assert!(shown.contains("\"biometrics\":false"));
    let out = crate::admin::set(&dir, &b"{\"mode\":\"saver\",\"biometrics\":true}"[..])
        .unwrap_or_default();
    assert!(out.contains("\"saver\""));
    assert!(
        crate::admin::show(&dir)
            .unwrap_or_default()
            .contains("\"mode\":\"saver\"")
    );
    assert!(crate::admin::set(&dir, &b"{\"mode\":\"turbo\"}"[..]).is_err());
    assert!(crate::admin::set(&dir, &b"{\"unknown\":1}"[..]).is_err());
    assert!(
        crate::admin::show(&dir)
            .unwrap_or_default()
            .contains("\"saver\"")
    );
}

#[test]
fn model_card_is_valid_and_missing_model_is_none() {
    assert!(crate::model::card().validate().is_ok());
    assert!(nuxiva_nvr_models::license_allowed(
        &crate::model::card().license
    ));
    assert!(crate::model::load(&temp("nomodel")).is_none());
    let dir = temp("badmodel");
    let _ = fs::write(dir.join(crate::model::MODEL_FILE), b"not a model");
    assert!(crate::model::load(&dir).is_none());
}

#[test]
fn luma_grid_has_expected_shape_and_values() {
    let rgb = vec![200u8; crate::pipeline::SIDE * crate::pipeline::SIDE * 3];
    let grid = crate::pipeline::luma_grid(&rgb);
    assert_eq!(grid.len(), GRID_W * GRID_H);
    assert!(grid.iter().all(|v| (195..=200).contains(v)));
    let mut p = Pipeline::new("cam1", &plan(), Vec::new(), None).unwrap_or_else(|_| unreachable!());
    assert!(p.step_rgb(&rgb, 0).is_ok());
    assert!(p.step_rgb(rgb.get(..10).unwrap_or(&[]), 1).is_err());
}

#[test]
fn hardware_decode_adds_hwaccel_before_input() {
    let args = grab::argv("rtsp://10.0.0.5/s", 5, true).unwrap_or_default();
    let hw = args.iter().position(|a| a == "-hwaccel");
    let input = args.iter().position(|a| a == "-i");
    assert!(hw.is_some() && hw < input);
    assert!(
        !grab::argv("rtsp://10.0.0.5/s", 5, false)
            .unwrap_or_default()
            .iter()
            .any(|a| a == "-hwaccel")
    );
}

#[test]
fn journal_survives_restart_and_is_searchable() {
    use nuxiva_nvr_event::{Event, Notice};
    let dir = temp("reader");
    let mut ring = KeyRing::new();
    let _ = ensure_day(&mut ring, "2026-12-28");
    let mut journal = nuxiva_nvr_store::Journal::new();
    let mut file = String::new();
    for (i, label) in ["person", "vehicle"].into_iter().enumerate() {
        let event = Event {
            id: format!("cam1-{i}"),
            camera: "cam1".to_owned(),
            label: label.to_owned(),
            start_ms: 1_000 + u64::try_from(i).unwrap_or(0),
            end_ms: 2_000,
            score_permille: 800,
            best_frame_ms: 1_000,
            origin: "internal".to_owned(),
        };
        let body = serde_json::to_vec(&Notice {
            kind: nuxiva_nvr_event::NoticeKind::New,
            event,
        })
        .unwrap_or_default();
        let _ = journal.append(
            &ring,
            "2026-12-28",
            1_000,
            &body,
            [u8::try_from(i).unwrap_or(0); 24],
        );
        if let Some(r) = journal.last() {
            file.push_str(&serde_json::to_string(r).unwrap_or_default());
            file.push('\n');
        }
    }
    let path = dir.join("journal.ndjson");
    let _ = fs::write(&path, &file);
    let loaded = crate::reader::load_journal(&path).unwrap_or_default();
    assert_eq!(loaded.len(), 2);
    assert_eq!(loaded.head(), journal.head());
    let all = crate::reader::events(&loaded, &ring);
    assert_eq!(all.len(), 2);
    let req = crate::reader::SearchRequest {
        text: "persona".to_owned(),
        now_ms: 10_000_000_000,
        offset_min: 0,
        limit: 10,
    };
    let hits = crate::reader::run_search(&all, &req);
    assert_eq!(hits.len(), 1);
    let _ = fs::write(&path, file.replace("\"seq\":1", "\"seq\":5"));
    assert!(crate::reader::load_journal(&path).is_err());
}

#[test]
fn publish_plan_announces_once_and_skips_old_or_invalid() {
    use nuxiva_nvr_event::Event;
    let mk = |id: &str, cam: &str, label: &str, at: u64| Event {
        id: id.to_owned(),
        camera: cam.to_owned(),
        label: label.to_owned(),
        start_ms: at,
        end_ms: at,
        score_permille: 700,
        best_frame_ms: at,
        origin: "internal".to_owned(),
    };
    let events = [
        mk("a", "cam1", "person", 100),
        mk("b", "cam1", "person", 200),
        mk("c", "../x", "person", 300),
        mk("d", "cam1", "person", 5),
    ];
    let msgs = crate::publish::plan(&events, 50, &|c: &str| c.to_owned());
    assert_eq!(
        msgs.iter()
            .filter(|m| m.topic.starts_with("homeassistant/"))
            .count(),
        1
    );
    assert_eq!(msgs.iter().filter(|m| m.payload == "on").count(), 2);
    assert!(msgs.iter().all(|m| !m.topic.contains("..")));
    assert!(
        msgs.iter()
            .filter(|m| m.topic.ends_with("/info"))
            .all(|m| !m.payload.contains("thumb"))
    );
}

#[test]
fn live_argv_copies_video_into_rolling_hls_and_rejects_bad_uri() {
    let out = std::path::Path::new("/tmp/live/cam");
    let args = crate::live::argv("rtsp://10.0.0.5/stream", out).unwrap_or_default();
    assert!(args.windows(2).any(|w| w == ["-c:v", "copy"]));
    assert!(args.iter().any(|a| a.contains("delete_segments")));
    assert!(args.last().is_some_and(|a| a.ends_with("index.m3u8")));
    assert!(crate::live::argv("file:///etc/passwd", out).is_err());
    assert!(crate::live::argv("rtsp://h/x -f", out).is_err());
}

#[test]
fn telegram_token_is_sealed_on_disk_and_never_shown() {
    let dir = temp("telegram");
    let patch = r#"{"telegram_enabled":true,"telegram_token":"123456789:AAH-abcdefghijklmnopqrstuvwxyz012345","telegram_chat":"-100123"}"#;
    let shown = crate::admin::set(&dir, patch.as_bytes()).unwrap_or_default();
    assert!(shown.contains("\"configured\":true"));
    assert!(!shown.contains("AAH-"));
    let again = crate::admin::show(&dir).unwrap_or_default();
    assert!(!again.contains("AAH-"));
    let raw = fs::read(dir.join("settings.bin")).unwrap_or_default();
    assert!(!raw.windows(4).any(|w| w == b"AAH-"));
    let plan = crate::admin::telegram_plan(&dir, 0).unwrap_or_default();
    assert!(plan.contains("\"enabled\":true"));
    assert!(crate::admin::set(&dir, br#"{"telegram_chat":"x;y"}"#.as_slice()).is_err());
    let bad = crate::admin::set(&dir, br#"{"telegram_token":"nope"}"#.as_slice());
    assert!(bad.is_err());
}

#[test]
fn telegram_texts_are_localised_deduplicated_and_capped() {
    use nuxiva_nvr_event::Event;
    let make = |id: &str, label: &str, t: u64| Event {
        id: id.to_owned(),
        camera: "ingresso".to_owned(),
        label: label.to_owned(),
        start_ms: t,
        end_ms: t,
        score_permille: 900,
        best_frame_ms: t,
        origin: "test".to_owned(),
    };
    let list = vec![
        make("a", "person", 30),
        make("b", "person", 20),
        make("c", "tree", 25),
    ];
    let out = crate::telegram::texts(&list, 0, "en");
    assert_eq!(out, vec!["Person on ingresso".to_owned()]);
    assert!(crate::telegram::texts(&list, 100, "it").is_empty());
}
