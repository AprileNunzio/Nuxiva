use std::time::Instant;

use nuxiva_cam_net::{AuthBudget, Target};
use nuxiva_cam_profiles::Candidate;
use nuxiva_cam_proto::{CamError, CamResult, Codec, StreamProfile, StreamRole};

use crate::describe::Describer;
use crate::rtsp::Rtsp;
use crate::uri;

#[derive(Debug)]
pub struct Hit {
    pub stream: StreamProfile,
}

fn stream(target: Target, candidate: &Candidate, sdp: &crate::sdp::Sdp) -> StreamProfile {
    let role = candidate.role;
    StreamProfile {
        token: format!(
            "{}{}",
            candidate.family,
            candidate.path.replace(['/', '?', '&', '='], "_")
        ),
        name: format!(
            "{} {}",
            candidate.family,
            if role == StreamRole::Main {
                "main"
            } else {
                "sub"
            }
        ),
        role,
        uri: uri::build(target.ip, candidate.port, &candidate.path, false),
        codec: sdp.codec.unwrap_or(Codec::Unknown),
        width: sdp.width,
        height: sdp.height,
        fps: 0,
        bitrate_kbps: 0,
        audio: sdp.audio,
        verified: true,
    }
}

pub fn run<R: Rtsp>(
    describer: &Describer<'_, R>,
    target: Target,
    candidates: &[Candidate],
    max_hits: usize,
    deadline: Instant,
    budget: &AuthBudget,
) -> CamResult<Vec<Hit>> {
    let mut hits: Vec<Hit> = Vec::new();
    for candidate in candidates {
        if Instant::now() >= deadline {
            break;
        }
        budget.ensure()?;
        match describer.describe(candidate.port, &candidate.path) {
            Ok(sdp) => hits.push(Hit {
                stream: stream(target, candidate, &sdp),
            }),
            Err(
                CamError::NoStream
                | CamError::NetUnreachable
                | CamError::Timeout
                | CamError::BadResponse,
            ) => {}
            Err(other) => return Err(other),
        }
        let has_main = hits.iter().any(|h| h.stream.role == StreamRole::Main);
        let has_sub = hits.iter().any(|h| h.stream.role == StreamRole::Sub);
        if hits.len() >= max_hits || (has_main && has_sub) {
            break;
        }
    }
    Ok(hits)
}
