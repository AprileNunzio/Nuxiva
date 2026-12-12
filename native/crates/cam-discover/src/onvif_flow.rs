use nuxiva_cam_net::{AuthBudget, Guard, Target};
use nuxiva_cam_onvif::client::{Credentials, OnvifClient};
use nuxiva_cam_onvif::http::Http;
use nuxiva_cam_onvif::parse::{self, ProfileInfo, Services};
use nuxiva_cam_onvif::soap;
use nuxiva_cam_proto::stream::assign_roles;
use nuxiva_cam_proto::{
    AccessRequest, CamError, CamResult, Capabilities, Capability, DeviceInfo, StreamProfile,
    Warning,
};

use crate::uri;

pub(crate) const DEVICE_PATH: &str = "/onvif/device_service";
pub(crate) const MEDIA_PATH: &str = "/onvif/media_service";
const MAX_STREAMS: usize = 8;

#[derive(Debug)]
pub struct Outcome {
    pub device: DeviceInfo,
    pub streams: Vec<StreamProfile>,
    pub capabilities: Capabilities,
    pub skew: i64,
    pub warnings: Vec<Warning>,
}

pub fn presence<H: Http>(http: &H, target: Target) -> CamResult<i64> {
    let budget = AuthBudget::new(1);
    let client = OnvifClient::new(http, target, None, &budget);
    let response = client.anonymous(DEVICE_PATH, &soap::system_date_time())?;
    if response.status != 200 {
        return Err(CamError::NotOnvif);
    }
    let camera = parse::system_time(&response.body)?;
    Ok(camera.saturating_sub(nuxiva_cam_onvif::time::now()))
}

pub(crate) fn credentials(request: &AccessRequest) -> Option<Credentials> {
    (!request.user.is_empty()).then(|| Credentials {
        user: request.user.clone(),
        password: request.password.clone(),
    })
}

pub(crate) fn service(
    xaddr: &str,
    fallback: &str,
    target: Target,
    guard: &Guard,
) -> CamResult<(Target, String)> {
    if xaddr.is_empty() {
        return Ok((target, fallback.to_owned()));
    }
    let parsed = uri::parse(xaddr, 80)?;
    guard.check_port(target.ip, parsed.port)?;
    Ok((target.with_port(parsed.port), parsed.path))
}

fn stream_uri(
    raw: &str,
    target: Target,
    guard: &Guard,
    warnings: &mut Vec<Warning>,
) -> CamResult<String> {
    let parsed = uri::parse(raw, 554)?;
    guard.check_port(target.ip, parsed.port)?;
    if parsed.host.parse() != Ok(target.ip) {
        warnings.push(Warning::new("cam.warning.uri_host_rewritten"));
    }
    Ok(uri::build(
        target.ip,
        parsed.port,
        &parsed.path,
        parsed.secure,
    ))
}

fn capabilities(services: &Services, profiles: &[ProfileInfo], snapshot: bool) -> Capabilities {
    let ptz = profiles.iter().any(|p| p.ptz);
    Capabilities::default()
        .with(Capability::Ptz, ptz || !services.ptz.is_empty())
        .with(Capability::Zoom, ptz)
        .with(Capability::Presets, !services.ptz.is_empty())
        .with(Capability::AudioIn, profiles.iter().any(|p| p.audio))
        .with(Capability::AudioOut, profiles.iter().any(|p| p.audio_out))
        .with(Capability::OnboardEvents, !services.events.is_empty())
        .with(Capability::OnboardAnalytics, !services.analytics.is_empty())
        .with(Capability::Imaging, !services.imaging.is_empty())
        .with(Capability::IoRelay, !services.device_io.is_empty())
        .with(Capability::Snapshot, snapshot)
}

fn streams<H: Http>(
    media: &OnvifClient<'_, H>,
    path: &str,
    list: &[ProfileInfo],
    target: Target,
    guard: &Guard,
    warnings: &mut Vec<Warning>,
) -> CamResult<Vec<StreamProfile>> {
    let mut out = Vec::new();
    for info in list.iter().take(MAX_STREAMS) {
        let body = media.call(path, &soap::stream_uri(&info.token))?.body;
        let raw = parse::uri(&body)?;
        out.push(parse::to_stream(
            info,
            stream_uri(&raw, target, guard, warnings)?,
            false,
        ));
    }
    assign_roles(&mut out);
    Ok(out)
}

pub fn collect<H: Http>(
    http: &H,
    guard: &Guard,
    target: Target,
    request: &AccessRequest,
    budget: &AuthBudget,
    skew: i64,
) -> CamResult<Outcome> {
    let mut device_client = OnvifClient::new(http, target, credentials(request), budget);
    device_client.set_skew(skew);
    let device = parse::device_info(
        &device_client
            .call(DEVICE_PATH, &soap::device_information())?
            .body,
    )?;
    let services = device_client
        .call(DEVICE_PATH, &soap::capabilities())
        .and_then(|r| parse::services(&r.body))
        .unwrap_or_default();
    let (media_target, media_path) = service(&services.media, MEDIA_PATH, target, guard)?;
    let mut media = OnvifClient::new(http, media_target, credentials(request), budget);
    media.set_skew(skew);
    let list = parse::profiles(&media.call(&media_path, &soap::profiles())?.body)?;
    let mut warnings = Vec::new();
    let found = streams(&media, &media_path, &list, target, guard, &mut warnings)?;
    let snapshot = list.first().is_some_and(|p| {
        media
            .call(&media_path, &soap::snapshot_uri(&p.token))
            .is_ok()
    });
    Ok(Outcome {
        device,
        streams: found,
        capabilities: capabilities(&services, &list, snapshot),
        skew,
        warnings,
    })
}
