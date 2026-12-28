use std::io::Read;
use std::process::{Child, Command, Stdio};

use nuxiva_cam_record::RecordSpec;

use crate::error::{ArgoError, ArgoResult};
use crate::pipeline::SIDE;

pub fn argv(uri: &str, fps: u8, hw_decode: bool) -> ArgoResult<Vec<String>> {
    let probe = RecordSpec {
        camera: "probe".to_owned(),
        uri: uri.to_owned(),
        root: "/".to_owned(),
        segment_s: 60,
        audio: false,
        masks: Vec::new(),
    };
    probe.validate().map_err(|_| ArgoError::Config)?;
    let fps = fps.clamp(1, 10);
    let filter = format!("fps={fps},scale={SIDE}:{SIDE},format=rgb24");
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
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    if hw_decode {
        args.splice(4..4, ["-hwaccel", "auto"].into_iter().map(str::to_owned));
    }
    args.push(uri.to_owned());
    for flag in ["-an", "-vf", &filter, "-f", "rawvideo", "-"] {
        args.push(flag.to_owned());
    }
    Ok(args)
}

pub fn spawn(ffmpeg: &str, uri: &str, fps: u8, hw_decode: bool) -> ArgoResult<Child> {
    Command::new(ffmpeg)
        .args(argv(uri, fps, hw_decode)?)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| ArgoError::Io)
}

pub fn read_frame<R: Read>(source: &mut R, buffer: &mut [u8]) -> bool {
    source.read_exact(buffer).is_ok()
}
