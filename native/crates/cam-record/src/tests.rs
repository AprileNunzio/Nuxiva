use std::fs;
use std::path::PathBuf;

use nuxiva_nvr_core::{Catalog, Policy};

use crate::backoff::Backoff;
use crate::command::RecordSpec;
use crate::error::RecordError;
use crate::{reaper, scan, stamp};

fn spec() -> RecordSpec {
    RecordSpec {
        camera: "cam1".into(),
        uri: "rtsp://u:p@192.168.1.5:554/live".into(),
        root: "/var/lib/nuxiva/nvr".into(),
        segment_s: 60,
        audio: false,
        masks: Vec::new(),
    }
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nuxiva-rec-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_default();
    dir
}

#[test]
fn argv_is_well_formed() {
    let args = spec().argv().unwrap_or_default();
    assert!(args.contains(&"copy".to_owned()));
    assert!(args.contains(&"-an".to_owned()));
    assert_eq!(
        args.last().map(String::as_str),
        Some("/var/lib/nuxiva/nvr/cam1/%Y%m%d-%H%M%S.mp4")
    );
    assert!(
        args.windows(2)
            .any(|w| w.first().map(String::as_str) == Some("-i")
                && w.get(1).is_some_and(|u| u.starts_with("rtsp://")))
    );
}

#[test]
fn spec_rejects_injection() {
    let mut s = spec();
    s.uri = "-f lavfi".into();
    assert_eq!(s.validate(), Err(RecordError::Uri));
    let mut s = spec();
    s.uri = "rtsp://a b".into();
    assert_eq!(s.validate(), Err(RecordError::Uri));
    let mut s = spec();
    s.uri = "file:///etc/passwd".into();
    assert_eq!(s.validate(), Err(RecordError::Uri));
    let mut s = spec();
    s.camera = "../x".into();
    assert_eq!(s.validate(), Err(RecordError::Camera));
    let mut s = spec();
    s.root = "/a/../b".into();
    assert_eq!(s.validate(), Err(RecordError::Root));
    let mut s = spec();
    s.segment_s = 1;
    assert_eq!(s.validate(), Err(RecordError::Segment));
}

#[test]
fn backoff_grows_caps_and_resets() {
    let mut b = Backoff::new(500, 8000);
    let delays: Vec<u64> = (0..7).map(|_| b.next_delay_ms()).collect();
    assert_eq!(delays, vec![500, 1000, 2000, 4000, 8000, 8000, 8000]);
    b.reset();
    assert_eq!(b.next_delay_ms(), 500);
}

#[test]
fn stamps() {
    assert_eq!(stamp::parse("19700101-000000"), Some(0));
    assert_eq!(stamp::parse("20000301-000000"), Some(951_868_800_000));
    assert_eq!(stamp::parse("20240229-120000"), Some(1_709_208_000_000));
    assert_eq!(stamp::parse("20230229-120000"), None);
    assert_eq!(stamp::parse("20261312-000000"), None);
    assert_eq!(stamp::parse("x"), None);
}

#[test]
fn scan_and_retention_and_reap() {
    let root = temp("scan");
    let dir = root.join("cam1");
    fs::create_dir_all(&dir).unwrap_or_default();
    for name in [
        "20240101-000000.mp4",
        "20240101-000100.mp4",
        "20240101-000200.mp4",
        "junk.mp4",
        "20240101-000300.txt",
    ] {
        fs::write(dir.join(name), vec![0u8; 1000]).unwrap_or_default();
    }
    let now = stamp::parse("20240101-000230").unwrap_or(0);
    let segments = scan::camera_segments(&root, "cam1", 60, false, now).unwrap_or_default();
    assert_eq!(segments.len(), 2);
    let mut catalog = Catalog::new();
    for s in segments {
        let _ = catalog.insert(s);
    }
    let policy = Policy {
        continuous_ms: u64::MAX,
        event_ms: u64::MAX,
        quota_bytes: 1000,
        event_pad_ms: 0,
        continuous_overrides: std::collections::BTreeMap::default(),
    };
    let plan = nuxiva_nvr_core::plan(&catalog, &policy, &[], now);
    assert_eq!(plan.evict.len(), 1);
    assert_eq!(reaper::apply(&root, &plan.evict), 1);
    assert!(!dir.join("20240101-000000.mp4").exists());
    assert!(dir.join("20240101-000100.mp4").exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn reaper_refuses_symlinks_and_traversal() {
    let root = temp("reap");
    let dir = root.join("cam1");
    fs::create_dir_all(&dir).unwrap_or_default();
    let target = root.join("secret.txt");
    fs::write(&target, b"x").unwrap_or_default();
    #[cfg(unix)]
    {
        let _ = std::os::unix::fs::symlink(&target, dir.join("20240101-000000.mp4"));
        assert_eq!(
            reaper::remove(&root, "cam1", "20240101-000000"),
            Err(RecordError::Path)
        );
        assert!(target.exists());
    }
    assert_eq!(reaper::remove(&root, "..", "x"), Err(RecordError::Path));
    assert_eq!(reaper::remove(&root, "cam1", "nope"), Ok(false));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn config_validation() {
    use crate::config::Config;
    let ok = r#"{"root":"/r","status":"/s.json","ffmpeg":"/usr/bin/ffmpeg","segment_s":60,"quota_bytes":0,"continuous_ms":1000,"cameras":[{"camera":"c1","uri":"rtsp://h/x"}]}"#;
    let parsed: Config = serde_json::from_str(ok).unwrap_or_else(|e| unreachable!("{e}"));
    assert_eq!(parsed.validate(), Ok(()));
    let bad = ok.replace("rtsp://h/x", "http://h/x");
    let parsed: Config = serde_json::from_str(&bad).unwrap_or_else(|e| unreachable!("{e}"));
    assert_eq!(parsed.validate(), Err(RecordError::Uri));
    assert!(
        serde_json::from_str::<Config>(&ok.replace("\"root\"", "\"extra\":1,\"root\"")).is_err()
    );
}

#[test]
fn status_is_written_atomically() {
    use crate::status::{CameraState, Shared};
    let dir = temp("status");
    let mut shared = Shared::default();
    shared.set("c1", CameraState::Recording, 2);
    let path = dir.join("status.json");
    assert_eq!(shared.write(&path, 5), Ok(()));
    let text = fs::read_to_string(&path).unwrap_or_default();
    assert!(text.contains("\"recording\"") && text.contains("\"restarts\":2"));
    assert!(!dir.join("status.tmp").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn seal_round_trip_removes_plain_and_reaper_handles_sealed() {
    use crate::seal;
    use std::os::unix::fs::PermissionsExt;
    let dir = temp("seal");
    let camera_dir = dir.join("cam1");
    fs::create_dir_all(&camera_dir).unwrap_or_default();
    let payload = vec![7u8; 200_000];
    fs::write(camera_dir.join("20260101-000000.mp4"), &payload).unwrap_or_default();
    let key = [9u8; 32];
    let now = stamp::parse("20260101-000000").unwrap_or(0) + 120_000;
    let done = seal::seal_camera(&dir, "cam1", &key, 60, false, now).unwrap_or(0);
    assert_eq!(done, 1);
    assert!(!camera_dir.join("20260101-000000.mp4").exists());
    let sealed = fs::read(camera_dir.join("20260101-000000.nvx")).unwrap_or_default();
    assert!(!sealed.windows(64).any(|w| w.iter().all(|b| *b == 7)));
    let plain = seal::open(&dir, &key, "cam1", "20260101-000000").unwrap_or_default();
    assert_eq!(plain, payload);
    assert!(seal::open(&dir, &[1u8; 32], "cam1", "20260101-000000").is_err());
    let segments = scan::camera_segments(&dir, "cam1", 60, false, now).unwrap_or_default();
    assert_eq!(segments.len(), 1);
    assert_eq!(reaper::remove(&dir, "cam1", "20260101-000000"), Ok(true));
    let key_path = dir.join("key");
    fs::write(&key_path, [3u8; 32]).unwrap_or_default();
    fs::set_permissions(&key_path, fs::Permissions::from_mode(0o644)).unwrap_or_default();
    assert!(seal::load_key(&key_path).is_err());
    fs::set_permissions(&key_path, fs::Permissions::from_mode(0o600)).unwrap_or_default();
    assert!(seal::load_key(&key_path).is_ok());
}

#[test]
fn masks_force_reencode_and_are_validated() {
    let mut s = spec();
    s.masks = vec![[100, 200, 300, 400]];
    let args = s.argv().unwrap_or_default();
    assert!(args.contains(&"libx264".to_owned()));
    assert!(!args.contains(&"copy".to_owned()));
    assert!(args.iter().any(|a| a.starts_with("drawbox=x=iw*100/1000")));
    s.masks = vec![[900, 0, 200, 10]];
    assert_eq!(s.validate(), Err(RecordError::Camera));
    s.masks = vec![[0, 0, 0, 10]];
    assert_eq!(s.validate(), Err(RecordError::Camera));
}

#[test]
fn events_promote_marked_segments_and_survive_continuous_expiry() {
    let dir = temp("events");
    let camera_dir = dir.join("cam1");
    fs::create_dir_all(&camera_dir).unwrap_or_default();
    for stem in ["20260101-000000", "20260101-000100", "20260101-000200"] {
        fs::write(camera_dir.join(format!("{stem}.mp4")), [1u8; 64]).unwrap_or_default();
    }
    let base = stamp::parse("20260101-000000").unwrap_or(0);
    let now = base + 3_600_000;
    let mut catalog = Catalog::new();
    for s in scan::camera_segments(&dir, "cam1", 60, false, now).unwrap_or_default() {
        let _ = catalog.insert(s);
    }
    let policy = Policy {
        continuous_ms: 600_000,
        event_ms: 86_400_000,
        quota_bytes: 0,
        event_pad_ms: 5_000,
        continuous_overrides: std::collections::BTreeMap::new(),
    };
    let times = vec![("cam1".to_owned(), base + 70_000)];
    let plan = nuxiva_nvr_core::plan(&catalog, &policy, &times, now);
    assert_eq!(plan.promote.len(), 1);
    assert_eq!(crate::mark::promote(&dir, &plan.promote), 1);
    let again = scan::camera_segments(&dir, "cam1", 60, false, now).unwrap_or_default();
    assert_eq!(
        again
            .iter()
            .filter(|s| s.tier == nuxiva_nvr_core::Tier::Event)
            .count(),
        1
    );
    let mut catalog = Catalog::new();
    for s in again {
        let _ = catalog.insert(s);
    }
    let second = nuxiva_nvr_core::plan(&catalog, &policy, &[], now);
    assert_eq!(second.expire.len(), 2);
    assert_eq!(reaper::apply(&dir, &second.expire), 2);
    assert!(camera_dir.join("20260101-000100.mp4").exists());
}

#[test]
fn events_file_is_validated() {
    let dir = temp("evfile");
    let path = dir.join("events.json");
    fs::write(&path, r#"{"cam1":[1,2],"../x":[3]}"#).unwrap_or_default();
    let loaded = crate::events::load(&path);
    assert_eq!(loaded.len(), 2);
    fs::write(&path, "nope").unwrap_or_default();
    assert!(crate::events::load(&path).is_empty());
}
