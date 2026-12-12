use nuxiva_cam_net::{AuthBudget, Guard};
use nuxiva_cam_onvif::client::OnvifClient;
use nuxiva_cam_onvif::encoder::{EncoderChange, parse_config, set_body};
use nuxiva_cam_onvif::http::Http;
use nuxiva_cam_onvif::parse;
use nuxiva_cam_onvif::soap;
use nuxiva_cam_proto::{AccessRequest, CamError, CamResult};
use serde::{Deserialize, Serialize};

use crate::onvif_flow::{DEVICE_PATH, MEDIA_PATH, credentials, presence, service};
use crate::settings::Settings;

#[derive(Debug, Clone, Deserialize)]
pub struct ApplyRequest {
    #[serde(flatten)]
    pub access: AccessRequest,
    pub profile: String,
    #[serde(default)]
    pub fps: Option<u32>,
    #[serde(default)]
    pub bitrate_kbps: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Applied {
    pub profile: String,
    pub fps: u32,
    pub bitrate_kbps: u32,
}

const MAX_TOKEN: usize = 64;

fn token_ok(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_TOKEN
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':'))
}

pub fn run<H: Http>(
    http: &H,
    guard: &Guard,
    settings: &Settings,
    request: &ApplyRequest,
) -> CamResult<Applied> {
    request.access.validate()?;
    let change = EncoderChange {
        fps: request.fps,
        bitrate_kbps: request.bitrate_kbps,
    };
    change.validate()?;
    if !token_ok(&request.profile) {
        return Err(CamError::InvalidInput);
    }
    let target = guard.resolve(&request.access.host, request.access.port)?;
    let ports: Vec<u16> = if request.access.port == 0 {
        settings.http_ports.clone()
    } else {
        vec![request.access.port]
    };
    let (candidate, skew) = ports
        .iter()
        .find_map(|p| {
            let t = target.with_port(*p);
            presence(http, t).ok().map(|s| (t, s))
        })
        .ok_or(CamError::NotOnvif)?;
    let budget = AuthBudget::new(settings.auth_attempts);
    let mut device = OnvifClient::new(http, candidate, credentials(&request.access), &budget);
    device.set_skew(skew);
    let services = device
        .call(DEVICE_PATH, &soap::capabilities())
        .and_then(|r| parse::services(&r.body))
        .unwrap_or_default();
    let (media_target, media_path) = service(&services.media, MEDIA_PATH, candidate, guard)?;
    let mut media = OnvifClient::new(http, media_target, credentials(&request.access), &budget);
    media.set_skew(skew);
    let list = parse::profiles(&media.call(&media_path, &soap::profiles())?.body)?;
    let info = list
        .iter()
        .find(|p| p.token == request.profile && !p.encoder_token.is_empty())
        .ok_or(CamError::NoStream)?;
    let current = parse_config(
        &media
            .call(&media_path, &soap::get_encoder(&info.encoder_token))?
            .body,
    )?;
    media.call(&media_path, &set_body(&current, &change))?;
    Ok(Applied {
        profile: info.token.clone(),
        fps: change.fps.unwrap_or(current.fps),
        bitrate_kbps: change.bitrate_kbps.unwrap_or(current.bitrate),
    })
}
