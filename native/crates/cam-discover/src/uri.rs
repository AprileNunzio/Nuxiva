use std::net::IpAddr;

use nuxiva_cam_proto::{CamError, CamResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub secure: bool,
    pub host: String,
    pub port: u16,
    pub path: String,
}

pub fn parse(text: &str, default_port: u16) -> CamResult<Parsed> {
    let (scheme, rest) = text.split_once("://").ok_or(CamError::BadResponse)?;
    let secure = match scheme.to_ascii_lowercase().as_str() {
        "rtsp" | "http" => false,
        "rtsps" | "https" => true,
        _ => return Err(CamError::BadResponse),
    };
    let (authority, path) = match rest.find('/') {
        Some(i) => (rest.get(..i).unwrap_or(""), rest.get(i..).unwrap_or("/")),
        None => (rest, "/"),
    };
    let hostport = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') => {
            (h, p.parse::<u16>().map_err(|_| CamError::BadResponse)?)
        }
        _ => (hostport, default_port),
    };
    if host.is_empty() || port == 0 {
        return Err(CamError::BadResponse);
    }
    Ok(Parsed {
        secure,
        host: host.to_owned(),
        port,
        path: path.to_owned(),
    })
}

#[must_use]
pub fn build(ip: IpAddr, port: u16, path: &str, secure: bool) -> String {
    let scheme = if secure { "rtsps" } else { "rtsp" };
    let host = match ip {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => format!("[{v6}]"),
    };
    format!("{scheme}://{host}:{port}{path}")
}
