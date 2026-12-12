use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::auth::{NONCE, REALM, digest_ok, wsse_ok};
use crate::config::{AuthMode, SimConfig};
use crate::xml;

#[derive(Debug)]
pub struct Shared {
    pub config: SimConfig,
    pub http_port: u16,
    pub rtsp_port: u16,
    pub rejections: AtomicUsize,
    pub applied: Mutex<Vec<String>>,
}

fn read_request(stream: &mut TcpStream) -> Option<(String, String)> {
    let mut data = Vec::new();
    let mut chunk = [0_u8; 2048];
    loop {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(chunk.get(..n)?);
        let text = String::from_utf8_lossy(&data).into_owned();
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let length = head
                .lines()
                .find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .and_then(|v| v.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            if body.len() >= length {
                return Some((head.to_owned(), body.to_owned()));
            }
        }
    }
    None
}

fn reply(stream: &mut TcpStream, status: &str, extra: &str, body: &str) {
    let message = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/soap+xml\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(message.as_bytes());
}

fn authorised(shared: &Shared, head: &str, body: &str) -> bool {
    let config = &shared.config;
    let digest_header = head
        .lines()
        .find_map(|l| l.strip_prefix("Authorization: "))
        .filter(|h| digest_ok(h, "POST", &config.user, &config.password));
    match config.auth {
        AuthMode::Open => true,
        AuthMode::Wsse => wsse_ok(body, &config.user, &config.password),
        AuthMode::Digest => digest_header.is_some(),
        AuthMode::Either => {
            digest_header.is_some() || wsse_ok(body, &config.user, &config.password)
        }
    }
}

fn answer(shared: &Shared, body: &str) -> String {
    let config = &shared.config;
    if body.contains("GetSystemDateAndTime") {
        xml::envelope(&xml::system_time(config.clock_offset_s))
    } else if body.contains("GetDeviceInformation") {
        xml::envelope(&xml::device_info(config))
    } else if body.contains("GetCapabilities") {
        xml::envelope(&xml::capabilities(shared.http_port))
    } else if body.contains("GetProfiles") {
        xml::envelope(&xml::profiles(config))
    } else if body.contains("<GetVideoEncoderConfiguration") {
        let token = body
            .split("<ConfigurationToken>")
            .nth(1)
            .and_then(|t| t.split('<').next())
            .unwrap_or("");
        xml::envelope(&xml::encoder_config(config, token))
    } else if body.contains("<SetVideoEncoderConfiguration") {
        if let Ok(mut guard) = shared.applied.lock() {
            guard.push(body.to_owned());
        }
        xml::envelope("<trt:SetVideoEncoderConfigurationResponse/>")
    } else if body.contains("GetStreamUri") {
        let token = body
            .split("<ProfileToken>")
            .nth(1)
            .and_then(|t| t.split('<').next())
            .unwrap_or("");
        xml::envelope(&xml::stream_uri(config, token, shared.rtsp_port))
    } else {
        xml::fault()
    }
}

pub fn serve(shared: &Arc<Shared>, mut stream: TcpStream) {
    let Some((head, body)) = read_request(&mut stream) else {
        return;
    };
    if !shared.config.onvif {
        reply(&mut stream, "404 Not Found", "", "");
        return;
    }
    let anonymous = body.contains("GetSystemDateAndTime");
    if !anonymous && !authorised(shared, &head, &body) {
        shared.rejections.fetch_add(1, Ordering::SeqCst);
        match shared.config.auth {
            AuthMode::Digest | AuthMode::Either => {
                let challenge = format!(
                    "WWW-Authenticate: Digest realm=\"{REALM}\", nonce=\"{NONCE}\", qop=\"auth\"\r\n"
                );
                reply(&mut stream, "401 Unauthorized", &challenge, "");
            }
            _ => reply(&mut stream, "400 Bad Request", "", &xml::fault()),
        }
        return;
    }
    reply(&mut stream, "200 OK", "", &answer(shared, &body));
}
