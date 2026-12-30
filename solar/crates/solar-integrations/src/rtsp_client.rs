use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

use solar_domain::{SolarError, SolarResult};

use crate::media::validate_stream_url;
use crate::rtsp::{Challenge, MAX_RESPONSE, Media, Response, parse_sdp, request};

const TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
pub struct Credentials {
    pub user: String,
    pub password: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamInfo {
    pub media: Vec<Media>,
    pub options: Vec<String>,
}

fn io_error(source: &std::io::Error) -> SolarError {
    SolarError::io("solar.error.integrations.rtsp_io", source)
}

fn exchange(stream: &mut TcpStream, bytes: &[u8]) -> SolarResult<Response> {
    stream.write_all(bytes).map_err(|e| io_error(&e))?;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        if let Some((response, _)) = Response::parse(&buf)? {
            return Ok(response);
        }
        if buf.len() > MAX_RESPONSE {
            return Err(SolarError::limit("solar.error.integrations.rtsp_size"));
        }
        let read = stream.read(&mut chunk).map_err(|e| io_error(&e))?;
        if read == 0 {
            return Err(SolarError::invalid("solar.error.integrations.rtsp"));
        }
        buf.extend_from_slice(chunk.get(..read).unwrap_or(&[]));
    }
}

fn cnonce(seed: u64) -> String {
    format!("{seed:016x}")
}

pub fn probe_validated(
    url: &str,
    credentials: Option<&Credentials>,
    seed: u64,
) -> SolarResult<StreamInfo> {
    validate_stream_url(url)?;
    let authority = url
        .strip_prefix("rtsp://")
        .or_else(|| url.strip_prefix("rtsps://"))
        .and_then(|rest| rest.split('/').next())
        .ok_or_else(|| SolarError::invalid("solar.error.integrations.url"))?;
    let default_port = if url.starts_with("rtsps://") {
        322
    } else {
        554
    };
    let addr = if authority.contains(':') {
        authority.to_owned()
    } else {
        format!("{authority}:{default_port}")
    };
    let socket = addr
        .to_socket_addrs()
        .map_err(|e| io_error(&e))?
        .next()
        .ok_or_else(|| SolarError::invalid("solar.error.integrations.host"))?;
    describe_at(socket, url, credentials, seed)
}

pub(crate) fn describe_at(
    socket: SocketAddr,
    url: &str,
    credentials: Option<&Credentials>,
    seed: u64,
) -> SolarResult<StreamInfo> {
    let mut stream = TcpStream::connect_timeout(&socket, TIMEOUT).map_err(|e| io_error(&e))?;
    stream
        .set_read_timeout(Some(TIMEOUT))
        .map_err(|e| io_error(&e))?;
    stream
        .set_write_timeout(Some(TIMEOUT))
        .map_err(|e| io_error(&e))?;
    let options = exchange(&mut stream, &request("OPTIONS", url, 1, &[])?)?;
    let methods: Vec<String> = options.headers.get("public").map_or_else(Vec::new, |v| {
        v.split(',').map(|m| m.trim().to_owned()).collect()
    });
    let accept = [("Accept", "application/sdp".to_owned())];
    let mut response = exchange(&mut stream, &request("DESCRIBE", url, 2, &accept)?)?;
    if response.status == 401 {
        let creds =
            credentials.ok_or_else(|| SolarError::denied("solar.error.integrations.rtsp_auth"))?;
        let header = response
            .headers
            .get("www-authenticate")
            .ok_or_else(|| SolarError::denied("solar.error.integrations.rtsp_auth"))?;
        let challenge = Challenge::parse(header)?;
        let auth =
            challenge.authorization(&creds.user, &creds.password, "DESCRIBE", url, &cnonce(seed));
        let retry = [
            ("Accept", "application/sdp".to_owned()),
            ("Authorization", auth),
        ];
        response = exchange(&mut stream, &request("DESCRIBE", url, 3, &retry)?)?;
    }
    match response.status {
        200 => {}
        401 | 403 => return Err(SolarError::denied("solar.error.integrations.rtsp_auth")),
        _ => return Err(SolarError::invalid("solar.error.integrations.rtsp_status")),
    }
    let body = std::str::from_utf8(&response.body)
        .map_err(|_| SolarError::invalid("solar.error.integrations.rtsp"))?;
    Ok(StreamInfo {
        media: parse_sdp(body),
        options: methods,
    })
}
