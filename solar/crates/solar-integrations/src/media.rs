use core::net::IpAddr;

use solar_domain::{SolarError, SolarResult};

pub fn validate_stream_url(url: &str) -> SolarResult<String> {
    let rest = url
        .strip_prefix("rtsp://")
        .or_else(|| url.strip_prefix("rtsps://"))
        .ok_or_else(|| SolarError::invalid("solar.error.integrations.scheme"))?;
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    if authority.contains('@') || url.len() > 256 || url.chars().any(|c| c.is_control() || c == ' ')
    {
        return Err(SolarError::invalid("solar.error.integrations.url"));
    }
    let host = authority.rsplit_once(':').map_or(authority, |(h, _)| h);
    let ip: IpAddr = host
        .parse()
        .map_err(|_| SolarError::denied("solar.error.integrations.host"))?;
    let private = match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.octets().first() == Some(&100),
        IpAddr::V6(v6) => (v6.segments().first().copied().unwrap_or(0) & 0xfe00) == 0xfc00,
    };
    if !private {
        return Err(SolarError::denied("solar.error.integrations.host"));
    }
    if path.contains("..") {
        return Err(SolarError::invalid("solar.error.integrations.url"));
    }
    Ok(format!("{host}/{path}"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListeningPolicy {
    pub camera: String,
    pub zone: String,
    pub private_zone: bool,
    pub enabled_by_user: bool,
    pub from_hour: u8,
    pub to_hour: u8,
    pub indicator: bool,
}

impl ListeningPolicy {
    #[must_use]
    pub const fn may_listen(&self, hour: u8, minors_present: bool) -> bool {
        if !self.enabled_by_user || self.private_zone || !self.indicator || minors_present {
            return false;
        }
        if self.from_hour <= self.to_hour {
            hour >= self.from_hour && hour < self.to_hour
        } else {
            hour >= self.from_hour || hour < self.to_hour
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundKind {
    GlassBreak,
    Alarm,
    Crying,
    Dog,
    Footsteps,
    Voice,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundEvent {
    pub camera: String,
    pub kind: SoundKind,
    pub confidence_permille: u16,
    pub at_ms: u64,
}

#[derive(Debug, Default)]
pub struct EventLog {
    events: Vec<SoundEvent>,
}

impl EventLog {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, event: SoundEvent) {
        if self.events.len() >= 4096 {
            self.events.remove(0);
        }
        self.events.push(event);
    }

    pub fn purge(&mut self, now_ms: u64, retention_ms: u64) -> usize {
        let before = self.events.len();
        self.events
            .retain(|e| now_ms.saturating_sub(e.at_ms) <= retention_ms);
        before.saturating_sub(self.events.len())
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.events.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}
