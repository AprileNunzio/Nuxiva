use serde::Serialize;

use nuxiva_cam_discover::uri;
use nuxiva_cam_net::{AuthBudget, Guard, Target};
use nuxiva_cam_onvif::client::{Credentials, OnvifClient};
use nuxiva_cam_onvif::http::Http;
use nuxiva_cam_onvif::{parse, soap as onvif};
use nuxiva_cam_proto::{AccessRequest, CamError, CamResult};

use crate::command::Command;
use crate::presets::{self, Preset};
use crate::soap;

const DEVICE_PATH: &str = "/onvif/device_service";
const MEDIA_PATH: &str = "/onvif/media_service";
const PTZ_PATH: &str = "/onvif/ptz_service";
const DEFAULT_PORT: u16 = 80;

#[derive(Debug, Default, Serialize)]
pub struct Outcome {
    pub ok: bool,
    pub presets: Vec<Preset>,
    pub token: String,
}

fn resolve(
    xaddr: &str,
    fallback: &str,
    target: Target,
    guard: &Guard,
) -> CamResult<(Target, String)> {
    if xaddr.is_empty() {
        return Ok((target, fallback.to_owned()));
    }
    let parsed = uri::parse(xaddr, DEFAULT_PORT)?;
    guard.check_port(target.ip, parsed.port)?;
    Ok((target.with_port(parsed.port), parsed.path))
}

fn credentials(request: &AccessRequest) -> Option<Credentials> {
    (!request.user.is_empty()).then(|| Credentials {
        user: request.user.clone(),
        password: request.password.clone(),
    })
}

fn profile_token<H: Http>(
    client: &OnvifClient<'_, H>,
    path: &str,
    wanted: &str,
) -> CamResult<String> {
    if !wanted.is_empty() {
        return Ok(wanted.to_owned());
    }
    let body = client.call(path, &onvif::profiles())?.body;
    parse::profiles(&body)?
        .into_iter()
        .find(|p| p.ptz)
        .map(|p| p.token)
        .ok_or(CamError::NoStream)
}

fn send<H: Http>(
    client: &OnvifClient<'_, H>,
    path: &str,
    command: &Command,
    profile: &str,
) -> CamResult<Outcome> {
    let body = match command {
        Command::Move { pan, tilt, zoom } => soap::continuous_move(profile, *pan, *tilt, *zoom),
        Command::Absolute { pan, tilt, zoom } => soap::absolute_move(profile, *pan, *tilt, *zoom),
        Command::Stop => soap::stop(profile),
        Command::Presets => soap::get_presets(profile),
        Command::Goto { preset } => soap::goto_preset(profile, preset),
        Command::SetPreset { name } => soap::set_preset(profile, name),
        Command::RemovePreset { preset } => soap::remove_preset(profile, preset),
    };
    let response = client.call(path, &body)?;
    let mut out = Outcome {
        ok: true,
        ..Outcome::default()
    };
    match command {
        Command::Presets => out.presets = presets::parse(&response.body)?,
        Command::SetPreset { .. } => {
            out.token = presets::created_token(&response.body).unwrap_or_default();
        }
        _ => {}
    }
    Ok(out)
}

pub fn execute<H: Http>(
    http: &H,
    guard: &Guard,
    request: &AccessRequest,
    profile: &str,
    command: &Command,
) -> CamResult<Outcome> {
    request.validate()?;
    command.validate()?;
    let port = if request.port == 0 {
        DEFAULT_PORT
    } else {
        request.port
    };
    let target = guard.resolve(&request.host, port)?;
    let budget = AuthBudget::new(2);
    let client = OnvifClient::new(http, target, credentials(request), &budget);
    let caps = client.call(DEVICE_PATH, &onvif::capabilities())?;
    let services = parse::services(&caps.body)?;
    let (media_target, media_path) = resolve(&services.media, MEDIA_PATH, target, guard)?;
    let (ptz_target, ptz_path) = resolve(&services.ptz, PTZ_PATH, target, guard)?;
    let media = OnvifClient::new(http, media_target, credentials(request), &budget);
    let token = profile_token(&media, &media_path, profile)?;
    let ptz = OnvifClient::new(http, ptz_target, credentials(request), &budget);
    send(&ptz, &ptz_path, command, &token)
}
