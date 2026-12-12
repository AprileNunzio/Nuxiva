use nuxiva_cam_proto::{CamError, CamResult};

use crate::soap::{NS_MEDIA, NS_SCHEMA};
use crate::xml;

pub const MIN_FPS: u32 = 1;
pub const MAX_FPS: u32 = 60;
pub const MIN_BITRATE: u32 = 64;
pub const MAX_BITRATE: u32 = 16_384;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EncoderChange {
    pub fps: Option<u32>,
    pub bitrate_kbps: Option<u32>,
}

impl EncoderChange {
    pub fn validate(&self) -> CamResult<()> {
        let fps_ok = self.fps.is_none_or(|v| (MIN_FPS..=MAX_FPS).contains(&v));
        let rate_ok = self
            .bitrate_kbps
            .is_none_or(|v| (MIN_BITRATE..=MAX_BITRATE).contains(&v));
        if (self.fps.is_some() || self.bitrate_kbps.is_some()) && fps_ok && rate_ok {
            Ok(())
        } else {
            Err(CamError::InvalidInput)
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EncoderConfig {
    pub token: String,
    pub name: String,
    pub use_count: u32,
    pub encoding: String,
    pub width: u32,
    pub height: u32,
    pub quality: String,
    pub fps: u32,
    pub interval: u32,
    pub bitrate: u32,
    pub gov: u32,
    pub profile: String,
    pub address: String,
    pub port: u32,
    pub ttl: u32,
    pub autostart: String,
    pub timeout: String,
}

fn number(source: &str, name: &str, fallback: u32) -> u32 {
    xml::text(source, name)
        .and_then(|t| t.trim().split('.').next().and_then(|n| n.parse().ok()))
        .unwrap_or(fallback)
}

fn word(source: &str, name: &str, fallback: &str) -> String {
    xml::text(source, name)
        .map(|t| t.trim().chars().take(64).collect::<String>())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| fallback.to_owned())
}

pub fn parse_config(body: &str) -> CamResult<EncoderConfig> {
    xml::guard(body)?;
    let element = xml::first(body, "Configuration").ok_or(CamError::BadResponse)?;
    let inner = element.inner;
    let token = xml::attr(element.attrs, "token").ok_or(CamError::BadResponse)?;
    let multicast = xml::first(inner, "Multicast").map_or("", |m| m.inner);
    Ok(EncoderConfig {
        token,
        name: word(inner, "Name", "video"),
        use_count: number(inner, "UseCount", 1),
        encoding: word(inner, "Encoding", ""),
        width: number(inner, "Width", 0),
        height: number(inner, "Height", 0),
        quality: word(inner, "Quality", "5"),
        fps: number(inner, "FrameRateLimit", 25),
        interval: number(inner, "EncodingInterval", 1),
        bitrate: number(inner, "BitrateLimit", 2048),
        gov: number(inner, "GovLength", 50),
        profile: word(inner, "H264Profile", &word(inner, "H265Profile", "")),
        address: word(multicast, "IPv4Address", "0.0.0.0"),
        port: number(multicast, "Port", 0),
        ttl: number(multicast, "TTL", 1),
        autostart: word(multicast, "AutoStart", "false"),
        timeout: word(inner, "SessionTimeout", "PT60S"),
    })
}

fn codec_block(config: &EncoderConfig) -> String {
    let upper = config.encoding.to_ascii_uppercase();
    let (tag, profile_tag) = match upper.as_str() {
        "H264" => ("H264", "H264Profile"),
        "H265" => ("H265", "H265Profile"),
        _ => return String::new(),
    };
    let profile = if config.profile.is_empty() {
        String::new()
    } else {
        format!(
            "<tt:{profile_tag}>{}</tt:{profile_tag}>",
            xml::escape(&config.profile)
        )
    };
    format!(
        "<tt:{tag}><tt:GovLength>{}</tt:GovLength>{profile}</tt:{tag}>",
        config.gov
    )
}

#[must_use]
pub fn set_body(config: &EncoderConfig, change: &EncoderChange) -> String {
    let fps = change.fps.unwrap_or(config.fps);
    let bitrate = change.bitrate_kbps.unwrap_or(config.bitrate);
    format!(
        "<SetVideoEncoderConfiguration xmlns=\"{NS_MEDIA}\" xmlns:tt=\"{NS_SCHEMA}\">\
<Configuration token=\"{token}\"><tt:Name>{name}</tt:Name><tt:UseCount>{use_count}</tt:UseCount>\
<tt:Encoding>{encoding}</tt:Encoding><tt:Resolution><tt:Width>{width}</tt:Width><tt:Height>{height}</tt:Height></tt:Resolution>\
<tt:Quality>{quality}</tt:Quality><tt:RateControl><tt:FrameRateLimit>{fps}</tt:FrameRateLimit>\
<tt:EncodingInterval>{interval}</tt:EncodingInterval><tt:BitrateLimit>{bitrate}</tt:BitrateLimit></tt:RateControl>\
{codec}<tt:Multicast><tt:Address><tt:Type>IPv4</tt:Type><tt:IPv4Address>{address}</tt:IPv4Address></tt:Address>\
<tt:Port>{port}</tt:Port><tt:TTL>{ttl}</tt:TTL><tt:AutoStart>{autostart}</tt:AutoStart></tt:Multicast>\
<tt:SessionTimeout>{timeout}</tt:SessionTimeout></Configuration><ForcePersistence>true</ForcePersistence>\
</SetVideoEncoderConfiguration>",
        token = xml::escape(&config.token),
        name = xml::escape(&config.name),
        use_count = config.use_count,
        encoding = xml::escape(&config.encoding),
        width = config.width,
        height = config.height,
        quality = xml::escape(&config.quality),
        interval = config.interval,
        codec = codec_block(config),
        address = xml::escape(&config.address),
        port = config.port,
        ttl = config.ttl,
        autostart = xml::escape(&config.autostart),
        timeout = xml::escape(&config.timeout),
    )
}
