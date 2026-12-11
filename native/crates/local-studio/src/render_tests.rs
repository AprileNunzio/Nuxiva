use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::media::{Media, MediaKind};
use crate::render::{parse_job, save_images};

static NEXT: AtomicU32 = AtomicU32::new(0);

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n0000";

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "nuxiva-studio-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).expect("dir");
    dir
}

fn job_json(dir: &str, stem: &str, size: &str) -> Vec<u8> {
    serde_json::json!({
        "model": "flux2-klein-4b",
        "prompt": "un faro al tramonto",
        "size": size,
        "out_dir": dir,
        "stem": stem,
    })
    .to_string()
    .into_bytes()
}

#[test]
fn parses_valid_job() {
    let dir = scratch();
    let job = parse_job(&job_json(dir.to_str().expect("utf8"), "image_1", "16:9")).expect("job");
    assert_eq!(job.stem, "image_1");
    assert_eq!(job.request.count, 1);
    assert_eq!(job.out_dir, dir);
}

#[test]
fn rejects_bad_jobs() {
    let dir = scratch();
    let root = dir.to_str().expect("utf8");
    assert!(parse_job(&job_json(root, "../evil", "1:1")).is_err());
    assert!(parse_job(&job_json(root, "Upper", "1:1")).is_err());
    assert!(parse_job(&job_json(root, "ok", "4000x4000")).is_err());
    assert!(parse_job(&job_json("relative/dir", "ok", "1:1")).is_err());
    assert!(parse_job(&job_json(&format!("{root}/../x"), "ok", "1:1")).is_err());
    assert!(parse_job(&job_json(&format!("{root}/missing"), "ok", "1:1")).is_err());
    assert!(parse_job(b"{\"model\":\"m\"}").is_err());
    assert!(parse_job(&vec![b' '; crate::MAX_JOB_BYTES + 1]).is_err());
    let extra = serde_json::json!({
        "model": "m", "prompt": "p", "size": "1:1", "out_dir": root, "stem": "s", "shell": "x"
    });
    assert!(parse_job(extra.to_string().as_bytes()).is_err());
}

#[cfg(unix)]
#[test]
fn rejects_symlinked_dir() {
    let dir = scratch();
    let link = dir.with_extension("link");
    std::os::unix::fs::symlink(&dir, &link).expect("symlink");
    assert!(parse_job(&job_json(link.to_str().expect("utf8"), "ok", "1:1")).is_err());
    fs::remove_file(link).expect("cleanup");
}

#[test]
fn saves_images_privately_without_overwrite() {
    let dir = scratch();
    let job = parse_job(&job_json(dir.to_str().expect("utf8"), "shot", "1:1")).expect("job");
    let media = Media::from_bytes(PNG.to_vec(), 1024).expect("media");
    let saved = save_images(&job, std::slice::from_ref(&media)).expect("saved");
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].mime, "image/png");
    assert!(saved[0].path.ends_with("shot_0.png"));
    assert_eq!(fs::read(&saved[0].path).expect("read"), PNG);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&saved[0].path)
            .expect("meta")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    assert!(save_images(&job, &[media]).is_err());
}

#[test]
fn refuses_non_images() {
    let dir = scratch();
    let job = parse_job(&job_json(dir.to_str().expect("utf8"), "aud", "1:1")).expect("job");
    let audio = Media {
        kind: MediaKind::Wav,
        bytes: b"RIFF0000WAVE".to_vec(),
    };
    assert!(save_images(&job, &[audio]).is_err());
    assert!(save_images(&job, &[]).is_err());
}
