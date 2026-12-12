use nuxiva_cam_proto::{CamError, CamResult, Codec, DeviceInfo, StreamProfile, StreamRole};

use crate::time::from_parts;
use crate::xml::{self, Element};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Services {
    pub media: String,
    pub ptz: String,
    pub events: String,
    pub imaging: String,
    pub analytics: String,
    pub device_io: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProfileInfo {
    pub token: String,
    pub name: String,
    pub codec: Option<Codec>,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_kbps: u32,
    pub audio: bool,
    pub audio_out: bool,
    pub ptz: bool,
    pub encoder_token: String,
}

#[must_use]
pub fn is_fault(body: &str) -> bool {
    xml::first(body, "Fault").is_some()
}

#[must_use]
pub fn is_auth_fault(body: &str) -> bool {
    let lower = body.to_ascii_lowercase();
    is_fault(body)
        && (lower.contains("notauthorized")
            || lower.contains("not authorized")
            || lower.contains("sender not"))
}

fn number(xml_text: &str, name: &str) -> u32 {
    xml::text(xml_text, name)
        .and_then(|t| t.trim().split('.').next().and_then(|n| n.parse().ok()))
        .unwrap_or(0)
}

pub fn system_time(body: &str) -> CamResult<i64> {
    let utc = xml::first(body, "UTCDateTime").ok_or(CamError::NotOnvif)?;
    let time = xml::first(utc.inner, "Time").ok_or(CamError::BadResponse)?;
    let date = xml::first(utc.inner, "Date").ok_or(CamError::BadResponse)?;
    let get = |e: &Element<'_>, n: &str| i64::from(number(e.inner, n));
    from_parts(
        get(&date, "Year"),
        get(&date, "Month"),
        get(&date, "Day"),
        get(&time, "Hour"),
        get(&time, "Minute"),
        get(&time, "Second"),
    )
    .ok_or(CamError::BadResponse)
}

pub fn device_info(body: &str) -> CamResult<DeviceInfo> {
    xml::guard(body)?;
    let field = |n: &str| {
        xml::text(body, n)
            .unwrap_or_default()
            .chars()
            .take(64)
            .collect::<String>()
    };
    let info = DeviceInfo {
        vendor: field("Manufacturer"),
        model: field("Model"),
        firmware: field("FirmwareVersion"),
        serial: field("SerialNumber"),
    };
    if info.vendor.is_empty() && info.model.is_empty() {
        Err(CamError::BadResponse)
    } else {
        Ok(info)
    }
}

fn service(body: &str, section: &str) -> String {
    xml::first(body, section)
        .and_then(|e| xml::text(e.inner, "XAddr"))
        .unwrap_or_default()
}

pub fn services(body: &str) -> CamResult<Services> {
    xml::guard(body)?;
    if xml::first(body, "Capabilities").is_none() {
        return Err(CamError::BadResponse);
    }
    Ok(Services {
        media: service(body, "Media"),
        ptz: service(body, "PTZ"),
        events: service(body, "Events"),
        imaging: service(body, "Imaging"),
        analytics: service(body, "Analytics"),
        device_io: service(body, "DeviceIO"),
    })
}

fn profile(element: &Element<'_>) -> Option<ProfileInfo> {
    let token = xml::attr(element.attrs, "token")?;
    let video = xml::first(element.inner, "VideoEncoderConfiguration");
    let (codec, width, height, fps, bitrate) = video.map_or((None, 0, 0, 0, 0), |v| {
        let resolution = xml::first(v.inner, "Resolution").map_or("", |r| r.inner);
        (
            xml::text(v.inner, "Encoding").map(|e| Codec::parse(&e)),
            number(resolution, "Width"),
            number(resolution, "Height"),
            number(v.inner, "FrameRateLimit"),
            number(v.inner, "BitrateLimit"),
        )
    });
    Some(ProfileInfo {
        name: xml::text(element.inner, "Name")
            .unwrap_or_else(|| token.clone())
            .chars()
            .take(48)
            .collect(),
        token,
        codec,
        width,
        height,
        fps,
        bitrate_kbps: bitrate,
        audio: xml::first(element.inner, "AudioEncoderConfiguration").is_some()
            || xml::first(element.inner, "AudioSourceConfiguration").is_some(),
        audio_out: xml::first(element.inner, "AudioOutputConfiguration").is_some()
            || xml::first(element.inner, "AudioDecoderConfiguration").is_some(),
        ptz: xml::first(element.inner, "PTZConfiguration").is_some(),
        encoder_token: video
            .and_then(|v| xml::attr(v.attrs, "token"))
            .unwrap_or_default(),
    })
}

pub fn profiles(body: &str) -> CamResult<Vec<ProfileInfo>> {
    xml::guard(body)?;
    let list: Vec<ProfileInfo> = xml::find_all(body, "Profiles")
        .iter()
        .filter_map(profile)
        .take(16)
        .collect();
    if list.is_empty() {
        Err(CamError::NoStream)
    } else {
        Ok(list)
    }
}

pub fn uri(body: &str) -> CamResult<String> {
    xml::guard(body)?;
    let value = xml::text(body, "Uri").ok_or(CamError::BadResponse)?;
    let value = value.trim();
    if value.len() > 512 || value.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(CamError::BadResponse);
    }
    Ok(value.to_owned())
}

#[must_use]
pub fn to_stream(info: &ProfileInfo, uri: String, verified: bool) -> StreamProfile {
    StreamProfile {
        token: info.token.clone(),
        name: info.name.clone(),
        role: StreamRole::Third,
        uri,
        codec: info.codec.unwrap_or(Codec::Unknown),
        width: info.width,
        height: info.height,
        fps: info.fps,
        bitrate_kbps: info.bitrate_kbps,
        audio: info.audio,
        verified,
    }
}
