use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use nuxiva_cam_record::RecordSpec;
use nuxiva_cam_record::config::Config;
use nuxiva_nvr_core::valid_id;

use crate::error::{ArgoError, ArgoResult};

pub const SEGMENT_S: &str = "2";
pub const LIST_SIZE: &str = "6";

#[must_use]
pub fn dir(state: &Path, camera: &str) -> PathBuf {
    state.join("live").join(camera)
}

pub fn argv(uri: &str, out: &Path) -> ArgoResult<Vec<String>> {
    let probe = RecordSpec {
        camera: "probe".to_owned(),
        uri: uri.to_owned(),
        root: "/".to_owned(),
        segment_s: 60,
        audio: false,
        masks: Vec::new(),
    };
    probe.validate().map_err(|_| ArgoError::Config)?;
    let segments = out.join("s%05d.ts");
    let playlist = out.join("index.m3u8");
    let mut args: Vec<String> = [
        "-nostdin",
        "-hide_banner",
        "-loglevel",
        "error",
        "-rtsp_transport",
        "tcp",
        "-timeout",
        "10000000",
        "-i",
        uri,
        "-an",
        "-c:v",
        "copy",
        "-f",
        "hls",
        "-hls_time",
        SEGMENT_S,
        "-hls_list_size",
        LIST_SIZE,
        "-hls_flags",
        "delete_segments+omit_endlist+independent_segments",
        "-hls_segment_filename",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    args.push(segments.to_string_lossy().into_owned());
    args.push(playlist.to_string_lossy().into_owned());
    Ok(args)
}

pub fn run(config_path: &Path, state: &Path, camera: &str) -> ArgoResult<()> {
    if !valid_id(camera) {
        return Err(ArgoError::Config);
    }
    let config = Config::load(config_path).map_err(|_| ArgoError::Config)?;
    let found = config
        .cameras
        .iter()
        .find(|c| c.camera == camera)
        .ok_or(ArgoError::Config)?;
    let out = dir(state, camera);
    let _ = fs::remove_dir_all(&out);
    fs::create_dir_all(&out).map_err(|_| ArgoError::Io)?;
    let args = argv(&found.uri, &out)?;
    let status = Command::new(&config.ffmpeg)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| ArgoError::Io)?;
    if status.success() {
        Ok(())
    } else {
        Err(ArgoError::Io)
    }
}
