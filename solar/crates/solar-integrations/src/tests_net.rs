use core::net::{IpAddr, Ipv4Addr};
use std::io::{Read, Write};
use std::net::TcpListener;

use crate::rtsp_client::describe_at;
use crate::*;

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
        .collect()
}

#[test]
fn coap_round_trips_with_extended_options_and_rejects_garbage() {
    let message = CoapMessage {
        kind: CoapKind::Confirmable,
        code: 0x01,
        message_id: 0x1234,
        token: vec![1, 2, 3],
        options: vec![
            (11, b"light".to_vec()),
            (11, b"on".to_vec()),
            (2049, vec![7; 300]),
        ],
        payload: b"{\"v\":1}".to_vec(),
    };
    let bytes = message.encode().expect("encode");
    assert_eq!(CoapMessage::decode(&bytes).expect("decode"), message);
    assert_eq!(message.option(11), Some(&b"light"[..]));
    assert!(CoapMessage::decode(&[]).is_err());
    assert!(CoapMessage::decode(&[0x80, 0, 0, 0]).is_err());
    assert!(CoapMessage::decode(&[0x49, 0, 0, 0]).is_err());
    assert!(CoapMessage::decode(&[0x40, 1, 0, 1, 0xff]).is_err());
    assert!(CoapMessage::decode(&[0x40, 1, 0, 1, 0xb5, 1]).is_err());
    assert!(CoapMessage::decode(&vec![0x40; COAP_MAX_MESSAGE + 1]).is_err());
}

#[test]
fn oscore_matches_rfc8613_key_derivation_vectors() {
    let secret = unhex("0102030405060708090a0b0c0d0e0f10");
    let salt = unhex("9e7ca92223786340");
    let client = OscoreContext::derive(&secret, &salt, &[], &[1]).expect("client");
    assert_eq!(
        client.sender_key(),
        unhex("f0910ed7295e6ad4b54fc793154302ff").as_slice()
    );
    assert_eq!(
        client.recipient_key(),
        unhex("ffb14e093c94c9cac9471648b4f98710").as_slice()
    );
    assert_eq!(
        client.common_iv(),
        unhex("4622d4dd6d944168eefb54987c").as_slice()
    );
}

#[test]
fn oscore_protects_requests_responses_and_blocks_replays_and_tampering() {
    let secret = [7u8; 16];
    let mut client = OscoreContext::derive(&secret, b"salt", b"c", b"s").expect("c");
    let mut server = OscoreContext::derive(&secret, b"salt", b"s", b"c").expect("s");
    let first = client.protect_request(b"toggle").expect("protect");
    let (plain, piv) = server
        .unprotect_request(&first.option, &first.ciphertext)
        .expect("unprotect");
    assert_eq!(plain, b"toggle");
    assert!(
        server
            .unprotect_request(&first.option, &first.ciphertext)
            .is_err()
    );
    let reply = server.protect_response(&piv, b"ok").expect("reply");
    assert_eq!(
        client.unprotect_response(&piv, &reply).expect("open"),
        b"ok"
    );
    let mut tampered = reply.clone();
    tampered[0] ^= 1;
    assert!(client.unprotect_response(&piv, &tampered).is_err());
    let second = client.protect_request(b"again").expect("second");
    let third = client.protect_request(b"third").expect("third");
    assert!(
        server
            .unprotect_request(&third.option, &third.ciphertext)
            .is_ok()
    );
    assert!(
        server
            .unprotect_request(&second.option, &second.ciphertext)
            .is_ok()
    );
    assert!(OscoreContext::derive(&secret, b"", b"x", b"x").is_err());
    assert!(OscoreContext::derive(&[1u8; 4], b"", b"a", b"b").is_err());
}

#[test]
fn digest_matches_rfc2069_vector_and_sdp_is_parsed() {
    let challenge = Challenge {
        realm: "testrealm@host.com".into(),
        nonce: "dcd98b7102dd2f0e8b11d0f600bfb0c093".into(),
        qop_auth: false,
    };
    let header = challenge.authorization("Mufasa", "CircleOfLife", "GET", "/dir/index.html", "x");
    assert!(header.contains("response=\"1949323746fe6a43ef61f9606e7febea\""));
    let parsed = Challenge::parse("Digest realm=\"r\", nonce=\"n\", qop=\"auth\"").expect("parse");
    assert!(parsed.qop_auth);
    assert!(Challenge::parse("Basic realm=\"r\"").is_err());
    let media = parse_sdp(
        "v=0\r\nm=video 0 RTP/AVP 96\r\na=rtpmap:96 H264/90000\r\na=control:track1\r\nm=audio 0 RTP/AVP 0\r\na=rtpmap:0 PCMU/8000\r\n",
    );
    assert_eq!(media.len(), 2);
    assert_eq!(media[0].codec, "H264");
    assert_eq!(media[0].control.as_deref(), Some("track1"));
    assert!(
        rtsp_request(
            "DESCRIBE",
            "rtsp://10.0.0.2/x",
            1,
            &[("X", "a\r\nb".into())]
        )
        .is_err()
    );
}

#[test]
fn interleaved_frames_wait_for_complete_data() {
    let mut buf = vec![b'$', 0, 0, 3, 1, 2];
    assert_eq!(interleaved_frame(&buf).expect("partial"), None);
    buf.push(3);
    buf.push(b'$');
    assert_eq!(
        interleaved_frame(&buf).expect("frame"),
        Some((0, vec![1, 2, 3], 7))
    );
    assert!(interleaved_frame(b"x").is_err());
}

#[test]
fn describe_authenticates_against_a_local_camera() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut seen = Vec::new();
        let mut buf = [0u8; 2048];
        let mut replies = 0;
        let body = "m=video 0 RTP/AVP 96\r\na=rtpmap:96 H265/90000\r\n";
        while replies < 3 {
            let n = stream.read(&mut buf).expect("read");
            seen.extend_from_slice(&buf[..n]);
            while let Some(end) = seen.windows(4).position(|w| w == b"\r\n\r\n") {
                let request = String::from_utf8_lossy(&seen[..end]).to_string();
                seen.drain(..end + 4);
                let reply = if request.starts_with("OPTIONS") {
                    "RTSP/1.0 200 OK\r\nCSeq: 1\r\nPublic: OPTIONS, DESCRIBE, SETUP\r\n\r\n"
                        .to_owned()
                } else if request.contains("Authorization: Digest") {
                    assert!(request.contains("username=\"admin\""));
                    format!(
                        "RTSP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                        body.len()
                    )
                } else {
                    "RTSP/1.0 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"cam\", nonce=\"abc\"\r\n\r\n".to_owned()
                };
                stream.write_all(reply.as_bytes()).expect("write");
                replies += 1;
            }
        }
    });
    let creds = Credentials {
        user: "admin".into(),
        password: "pw".into(),
    };
    let url = "rtsp://127.0.0.1/stream";
    let info = describe_at(addr, url, Some(&creds), 1).expect("describe");
    assert_eq!(info.media.first().map(|m| m.codec.as_str()), Some("H265"));
    assert!(info.options.iter().any(|m| m == "SETUP"));
    server.join().expect("join");
}

#[test]
fn probe_refuses_public_hosts_before_connecting() {
    assert!(probe_validated("rtsp://8.8.8.8/x", None, 0).is_err());
    assert!(probe_validated("http://10.0.0.2/x", None, 0).is_err());
}

#[test]
fn ssdp_accepts_only_matching_private_announcements_and_classifies() {
    let source = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 40));
    let datagram = b"HTTP/1.1 200 OK\r\nUSN: uuid:1::urn:x\r\nST: urn:schemas-upnp-org:device:RobotVacuum:1\r\nLOCATION: http://192.168.1.40:49152/desc.xml\r\nSERVER: Linux UPnP/1.0 Roborock/1.2\r\n\r\n";
    let found = parse_announcement(source, datagram).expect("announce");
    let rules = [ClassRule {
        needle: "roborock".into(),
        class: "robot.vacuum".into(),
    }];
    assert_eq!(classify(&found, &rules), Some("robot.vacuum"));
    let spoof = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 41));
    assert!(parse_announcement(spoof, datagram).is_err());
    assert!(parse_announcement(IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)), datagram).is_err());
    assert!(parse_announcement(source, b"GET / HTTP/1.1\r\n\r\n").is_err());
    let request = String::from_utf8(search_request("ssdp:all\r\nX: y", 2)).expect("utf8");
    assert!(!request.contains("X: y"));
}
