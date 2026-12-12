use std::io::{Read, Write};
use std::time::Duration;

use nuxiva_cam_net::{Target, connect};
use nuxiva_cam_proto::{CamError, CamResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtspReply {
    pub status: u16,
    pub challenges: Vec<String>,
    pub server: String,
    pub body: String,
}

pub trait Rtsp {
    fn request(
        &self,
        target: Target,
        method: &str,
        uri: &str,
        authorization: Option<&str>,
    ) -> CamResult<RtspReply>;
}

#[derive(Debug, Clone, Copy)]
pub struct StdRtsp {
    pub timeout: Duration,
}

impl Default for StdRtsp {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(3),
        }
    }
}

fn clean(value: &str) -> bool {
    value.len() <= 1024 && value.bytes().all(|b| b.is_ascii_graphic() || b == b' ')
}

fn parse(head: &str, body: &[u8]) -> CamResult<RtspReply> {
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .ok_or(CamError::BadResponse)?;
    let mut challenges = Vec::new();
    let mut server = String::new();
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        match name.trim().to_ascii_lowercase().as_str() {
            "www-authenticate" => challenges.push(value.trim().to_owned()),
            "server" => server = value.trim().chars().take(64).collect(),
            _ => {}
        }
    }
    Ok(RtspReply {
        status,
        challenges,
        server,
        body: String::from_utf8_lossy(body).into_owned(),
    })
}

fn read_reply(stream: &mut std::net::TcpStream) -> CamResult<RtspReply> {
    let mut data = Vec::new();
    let mut chunk = [0_u8; 2048];
    loop {
        let n = stream.read(&mut chunk).map_err(|_| CamError::Timeout)?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(chunk.get(..n).ok_or(CamError::BadResponse)?);
        if data.len() > 65_536 {
            return Err(CamError::TooLarge);
        }
        if let Some(split) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(data.get(..split).ok_or(CamError::BadResponse)?)
                .into_owned();
            let length = head
                .lines()
                .find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .and_then(|v| v.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            let start = split.saturating_add(4);
            if data.len() >= start.saturating_add(length) {
                return parse(
                    &head,
                    data.get(start..start.saturating_add(length)).unwrap_or(&[]),
                );
            }
        }
    }
    Err(CamError::BadResponse)
}

impl Rtsp for StdRtsp {
    fn request(
        &self,
        target: Target,
        method: &str,
        uri: &str,
        authorization: Option<&str>,
    ) -> CamResult<RtspReply> {
        if !clean(uri) || !clean(method) || authorization.is_some_and(|a| !clean(a)) {
            return Err(CamError::InvalidInput);
        }
        let mut stream = connect(target, self.timeout)?;
        let auth = authorization
            .map(|a| format!("Authorization: {a}\r\n"))
            .unwrap_or_default();
        let message = format!(
            "{method} {uri} RTSP/1.0\r\nCSeq: 1\r\nUser-Agent: nuxiva\r\nAccept: application/sdp\r\n{auth}\r\n"
        );
        stream
            .write_all(message.as_bytes())
            .map_err(|_| CamError::NetUnreachable)?;
        read_reply(&mut stream)
    }
}
