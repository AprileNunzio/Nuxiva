use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::media::Media;
use crate::speech::{is_speech, parse_speech_job, save_speech};

static NEXT: AtomicU32 = AtomicU32::new(0);

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "nuxiva-speech-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).expect("dir");
    dir
}

fn job(dir: &str, extra: &str) -> String {
    format!(
        r#"{{"kind":"speech","model":"kokoro","voice":"if_sara","text":"Ciao a tutti","out_dir":"{dir}","stem":"voce_1"{extra}}}"#
    )
}

fn wav() -> Vec<u8> {
    let mut bytes = b"RIFF".to_vec();
    bytes.extend_from_slice(&[36, 0, 0, 0]);
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes
}

#[test]
fn detects_and_parses_speech_jobs() {
    let path = scratch().to_string_lossy().into_owned();
    let raw = job(&path, "");
    assert!(is_speech(raw.as_bytes()));
    assert!(!is_speech(br#"{"prompt":"x"}"#));
    let parsed = parse_speech_job(raw.as_bytes()).expect("parse");
    assert_eq!(parsed.stem, "voce_1");
    assert_eq!(parsed.request.voice, "if_sara");
}

#[test]
fn refuses_unsafe_jobs() {
    let path = scratch().to_string_lossy().into_owned();
    assert!(parse_speech_job(job(&path, r#","format":"exe""#).as_bytes()).is_err());
    assert!(parse_speech_job(job(&path, r#","extra":1"#).as_bytes()).is_err());
    assert!(parse_speech_job(job("relative/dir", "").as_bytes()).is_err());
    assert!(parse_speech_job(job("/tmp/../etc", "").as_bytes()).is_err());
    let bad_stem = job(&path, "").replace("voce_1", "../x");
    assert!(parse_speech_job(bad_stem.as_bytes()).is_err());
}

#[test]
fn saves_audio_privately_and_never_overwrites() {
    let path = scratch().to_string_lossy().into_owned();
    let parsed = parse_speech_job(job(&path, "").as_bytes()).expect("parse");
    let audio = Media::from_bytes(wav(), 1 << 20).expect("media");
    let saved = save_speech(&parsed, &audio).expect("save");
    assert_eq!(saved[0].mime, "audio/wav");
    let mode = fs::metadata(&saved[0].path)
        .expect("meta")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600);
    assert!(save_speech(&parsed, &audio).is_err());
}
