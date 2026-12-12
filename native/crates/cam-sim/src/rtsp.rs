use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::auth::{NONCE, REALM, basic_ok, digest_ok};
use crate::http::Shared;

const SDP: &str = "v=0\r\no=- 1 1 IN IP4 127.0.0.1\r\ns=Sim\r\nt=0 0\r\nm=video 0 RTP/AVP 96\r\na=rtpmap:96 H264/90000\r\na=control:trackID=0\r\nm=audio 0 RTP/AVP 8\r\na=rtpmap:8 PCMA/8000\r\na=control:trackID=1\r\n";

fn read_head(stream: &mut TcpStream) -> Option<String> {
    let mut data = Vec::new();
    let mut chunk = [0_u8; 1024];
    while !data.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        data.extend_from_slice(chunk.get(..n)?);
    }
    Some(String::from_utf8_lossy(&data).into_owned())
}

fn reply(stream: &mut TcpStream, status: &str, extra: &str, body: &str, banner: &str) {
    let message = format!(
        "RTSP/1.0 {status}\r\nCSeq: 1\r\nServer: {banner}\r\n{extra}Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(message.as_bytes());
}

fn authorised(shared: &Shared, head: &str, method: &str) -> bool {
    let config = &shared.config;
    if !config.rtsp_auth {
        return true;
    }
    head.lines()
        .find_map(|l| l.strip_prefix("Authorization: "))
        .is_some_and(|h| {
            digest_ok(h, method, &config.user, &config.password)
                || basic_ok(h, &config.user, &config.password)
        })
}

pub fn serve(shared: &Arc<Shared>, mut stream: TcpStream) {
    let Some(head) = read_head(&mut stream) else {
        return;
    };
    let banner = shared.config.rtsp_banner.clone();
    let mut parts = head.lines().next().unwrap_or("").split_whitespace();
    let method = parts.next().unwrap_or("");
    let uri = parts.next().unwrap_or("");
    if method == "OPTIONS" {
        reply(
            &mut stream,
            "200 OK",
            "Public: OPTIONS, DESCRIBE, SETUP, PLAY\r\n",
            "",
            &banner,
        );
        return;
    }
    if !authorised(shared, &head, method) {
        shared.rejections.fetch_add(1, Ordering::SeqCst);
        let challenge =
            format!("WWW-Authenticate: Digest realm=\"{REALM}\", nonce=\"{NONCE}\"\r\n");
        reply(&mut stream, "401 Unauthorized", &challenge, "", &banner);
        return;
    }
    let path = uri
        .split_once("://")
        .and_then(|(_, rest)| rest.find('/').and_then(|i| rest.get(i..)))
        .unwrap_or("");
    if method == "DESCRIBE" && shared.config.rtsp_paths.iter().any(|p| p == path) {
        reply(
            &mut stream,
            "200 OK",
            "Content-Type: application/sdp\r\n",
            SDP,
            &banner,
        );
    } else {
        reply(&mut stream, "404 Not Found", "", "", &banner);
    }
}
