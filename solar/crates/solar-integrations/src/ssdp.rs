use core::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::net::UdpSocket;
use std::time::{Duration, Instant};

use solar_domain::{SolarError, SolarResult};

const MAX_DATAGRAM: usize = 2048;
const MAX_FOUND: usize = 256;
const GROUP: Ipv4Addr = Ipv4Addr::new(239, 255, 255, 250);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Announcement {
    pub source: IpAddr,
    pub usn: String,
    pub target: String,
    pub location: String,
    pub server: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassRule {
    pub needle: String,
    pub class: String,
}

fn private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => (v6.segments().first().copied().unwrap_or(0) & 0xfe00) == 0xfc00,
    }
}

#[must_use]
pub fn search_request(target: &str, mx_seconds: u8) -> Vec<u8> {
    let safe: String = target
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '-' | '_' | '.'))
        .collect();
    format!(
        "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: {mx_seconds}\r\nST: {safe}\r\n\r\n"
    )
    .into_bytes()
}

pub fn parse_announcement(source: IpAddr, datagram: &[u8]) -> SolarResult<Announcement> {
    let bad = || SolarError::invalid("solar.error.integrations.ssdp");
    if !private(source) {
        return Err(SolarError::denied("solar.error.integrations.host"));
    }
    let text = std::str::from_utf8(datagram).map_err(|_| bad())?;
    let mut lines = text.split("\r\n");
    let first = lines.next().ok_or_else(bad)?;
    if !(first.starts_with("HTTP/1.1 200") || first.starts_with("NOTIFY * HTTP/1.1")) {
        return Err(bad());
    }
    let (mut usn, mut target, mut location, mut server) = (None, None, None, None);
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        if value.len() > 256 || value.chars().any(char::is_control) {
            return Err(bad());
        }
        match name.trim().to_ascii_lowercase().as_str() {
            "usn" => usn = Some(value.to_owned()),
            "st" | "nt" => target = Some(value.to_owned()),
            "location" => location = Some(value.to_owned()),
            "server" => server = Some(value.to_owned()),
            _ => {}
        }
    }
    let location = location.ok_or_else(bad)?;
    let host = location
        .strip_prefix("http://")
        .and_then(|rest| rest.split('/').next())
        .map(|authority| authority.rsplit_once(':').map_or(authority, |(h, _)| h))
        .and_then(|h| h.parse::<IpAddr>().ok())
        .ok_or_else(bad)?;
    if host != source {
        return Err(SolarError::denied("solar.error.integrations.ssdp_location"));
    }
    Ok(Announcement {
        source,
        usn: usn.ok_or_else(bad)?,
        target: target.unwrap_or_default(),
        location,
        server: server.unwrap_or_default(),
    })
}

#[must_use]
pub fn classify<'a>(announcement: &Announcement, rules: &'a [ClassRule]) -> Option<&'a str> {
    let haystack = format!("{} {}", announcement.server, announcement.target).to_ascii_lowercase();
    rules
        .iter()
        .find(|rule| {
            !rule.needle.is_empty() && haystack.contains(&rule.needle.to_ascii_lowercase())
        })
        .map(|rule| rule.class.as_str())
}

pub fn scan(target: &str, window: Duration) -> SolarResult<Vec<Announcement>> {
    let io = |e: &std::io::Error| SolarError::io("solar.error.integrations.ssdp_io", e);
    let socket = UdpSocket::bind(("0.0.0.0", 0)).map_err(|e| io(&e))?;
    socket
        .send_to(&search_request(target, 2), SocketAddr::from((GROUP, 1900)))
        .map_err(|e| io(&e))?;
    let deadline = Instant::now()
        .checked_add(window)
        .ok_or_else(|| SolarError::invalid("solar.error.integrations.ssdp"))?;
    let mut found: Vec<Announcement> = Vec::new();
    let mut buf = [0u8; MAX_DATAGRAM];
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        socket
            .set_read_timeout(Some(left.max(Duration::from_millis(1))))
            .map_err(|e| io(&e))?;
        let Ok((len, from)) = socket.recv_from(&mut buf) else {
            break;
        };
        let Some(data) = buf.get(..len) else { continue };
        if let Ok(item) = parse_announcement(from.ip(), data) {
            if found.len() < MAX_FOUND && !found.iter().any(|f| f.usn == item.usn) {
                found.push(item);
            }
        }
    }
    Ok(found)
}
