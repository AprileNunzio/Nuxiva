use nuxiva_nvr_core::valid_id;

use crate::error::RecordError;

pub const MIN_SEGMENT_S: u32 = 10;
pub const MAX_SEGMENT_S: u32 = 600;
const MAX_URI: usize = 2048;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordSpec {
    pub camera: String,
    pub uri: String,
    pub root: String,
    pub segment_s: u32,
    pub audio: bool,
}

impl RecordSpec {
    pub fn validate(&self) -> Result<(), RecordError> {
        if !valid_id(&self.camera) {
            return Err(RecordError::Camera);
        }
        let scheme_ok = self.uri.starts_with("rtsp://") || self.uri.starts_with("rtsps://");
        let clean = !self.uri.is_empty()
            && self.uri.len() <= MAX_URI
            && !self.uri.starts_with('-')
            && !self
                .uri
                .chars()
                .any(|c| c.is_control() || c.is_whitespace());
        if !scheme_ok || !clean {
            return Err(RecordError::Uri);
        }
        if !self.root.starts_with('/') || self.root.contains("..") || self.root.contains('\0') {
            return Err(RecordError::Root);
        }
        if !(MIN_SEGMENT_S..=MAX_SEGMENT_S).contains(&self.segment_s) {
            return Err(RecordError::Segment);
        }
        Ok(())
    }

    pub fn argv(&self) -> Result<Vec<String>, RecordError> {
        self.validate()?;
        let mut args: Vec<String> = [
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-rtsp_transport",
            "tcp",
            "-timeout",
            "10000000",
            "-fflags",
            "+genpts",
            "-i",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        args.push(self.uri.clone());
        for flag in ["-map", "0:v:0", "-c:v", "copy"] {
            args.push(flag.to_owned());
        }
        if self.audio {
            for flag in ["-map", "0:a:0?", "-c:a", "aac"] {
                args.push(flag.to_owned());
            }
        } else {
            args.push("-an".to_owned());
        }
        for flag in [
            "-f",
            "segment",
            "-segment_format",
            "mp4",
            "-segment_format_options",
            "movflags=+frag_keyframe+empty_moov+default_base_moof",
            "-segment_atclocktime",
            "1",
            "-reset_timestamps",
            "1",
            "-strftime",
            "1",
            "-segment_time",
        ] {
            args.push(flag.to_owned());
        }
        args.push(self.segment_s.to_string());
        args.push(format!("{}/{}/%Y%m%d-%H%M%S.mp4", self.root, self.camera));
        Ok(args)
    }
}
