use core::net::SocketAddr;

use super::*;

fn addr(s: &str) -> SocketAddr {
    s.parse().expect("addr")
}

#[test]
fn binds_only_private_by_default() {
    let policy = BindPolicy::default();
    assert!(policy.check(addr("192.168.1.10:8080")).is_ok());
    assert!(policy.check(addr("127.0.0.1:8080")).is_ok());
    assert!(policy.check(addr("100.101.2.3:8080")).is_ok());
    assert!(policy.check(addr("0.0.0.0:8080")).is_err());
    assert!(policy.check(addr("[::]:8080")).is_err());
    assert!(policy.check(addr("8.8.8.8:8080")).is_err());
    assert!(
        BindPolicy {
            allow_public: true,
            ..policy
        }
        .check(addr("8.8.8.8:8080"))
        .is_ok()
    );
    assert!(
        BindPolicy {
            allow_public: true,
            ..policy
        }
        .check(addr("8.8.8.8:0"))
        .is_err()
    );
    assert_eq!(DEFAULT_PORT, 8080);
}

#[test]
fn private_ranges() {
    for ip in [
        "10.0.0.1",
        "172.16.0.1",
        "172.31.255.1",
        "192.168.0.1",
        "fd00::1",
    ] {
        assert!(is_private_ip(ip.parse().expect("ip")), "{ip}");
    }
    for ip in ["172.32.0.1", "11.0.0.1", "2001:db8::1"] {
        assert!(!is_private_ip(ip.parse().expect("ip")), "{ip}");
    }
}

#[test]
fn csrf_tokens_bound_to_session() {
    let guard = CsrfGuard::new([3; 32]);
    let token = guard.issue("sessione-a");
    assert!(guard.verify("sessione-a", &token).is_ok());
    assert!(guard.verify("sessione-b", &token).is_err());
    assert!(guard.verify("sessione-a", "").is_err());
    assert!(
        CsrfGuard::new([4; 32])
            .verify("sessione-a", &token)
            .is_err()
    );
}

#[test]
fn limiter_blocks_and_recovers() {
    let mut l = AttemptLimiter::new(3, 1000);
    for _ in 0..3 {
        l.hit("ip", 0).expect("ok");
    }
    assert!(l.hit("ip", 10).is_err());
    assert!(l.hit("altro", 10).is_ok());
    assert!(l.hit("ip", 1500).is_ok());
}

#[test]
fn headers_and_origins() {
    assert!(
        SECURITY_HEADERS
            .iter()
            .any(|(k, v)| *k == "X-Frame-Options" && *v == "DENY")
    );
    assert!(
        SECURITY_HEADERS
            .iter()
            .any(|(k, _)| *k == "Content-Security-Policy")
    );
    assert!(origin_allowed("https://nas:8080", &["https://nas:8080"]));
    assert!(!origin_allowed("null", &["null"]));
    assert!(!origin_allowed(
        "https://evil.example",
        &["https://nas:8080"]
    ));
}

fn console() -> Console {
    Console {
        csrf: CsrfGuard::new([5; 32]),
        limiter: AttemptLimiter::new(100, 1000),
        origins: vec!["https://nas:8080".to_owned()],
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn health_has_security_headers() {
    let mut c = console();
    let reply = text(&c.handle("ip", 0, b"GET /health HTTP/1.1\r\nHost: nas\r\n\r\n"));
    assert!(reply.starts_with("HTTP/1.1 200"));
    assert!(reply.contains("X-Frame-Options: DENY"));
    assert!(reply.contains("Content-Security-Policy"));
}

#[test]
fn malformed_and_hostile_requests_rejected() {
    let mut c = console();
    for head in [
        &b"GET /../etc/passwd HTTP/1.1\r\n\r\n"[..],
        b"DELETE /health HTTP/1.1\r\n\r\n",
        b"GET /health HTTP/1.0\r\n\r\n",
        b"GET /health HTTP/1.1\r\nbroken\r\n\r\n",
        b"\xff\xfe",
    ] {
        assert!(text(&c.handle("ip", 0, head)).starts_with("HTTP/1.1 400"));
    }
    assert!(text(&c.handle("ip", 0, b"GET /x HTTP/1.1\r\n\r\n")).starts_with("HTTP/1.1 404"));
    let big = vec![b'a'; MAX_HEAD_BYTES + 1];
    assert!(text(&c.handle("ip", 0, &big)).starts_with("HTTP/1.1 400"));
}

#[test]
fn post_requires_origin_and_csrf() {
    let mut c = console();
    let token = c.csrf.issue("s1");
    let no_csrf = b"POST /health HTTP/1.1\r\nOrigin: https://nas:8080\r\n\r\n".to_vec();
    assert!(text(&c.handle("ip", 0, &no_csrf)).starts_with("HTTP/1.1 403"));
    let bad_origin = format!(
        "POST /health HTTP/1.1\r\nOrigin: https://evil\r\nX-Session: s1\r\nX-CSRF-Token: {token}\r\n\r\n"
    );
    assert!(text(&c.handle("ip", 0, bad_origin.as_bytes())).starts_with("HTTP/1.1 403"));
    let good = format!(
        "POST /health HTTP/1.1\r\nOrigin: https://nas:8080\r\nX-Session: s1\r\nX-CSRF-Token: {token}\r\n\r\n"
    );
    assert!(text(&c.handle("ip", 0, good.as_bytes())).starts_with("HTTP/1.1 404"));
}

#[test]
fn rate_limit_applies_per_peer() {
    let mut c = console();
    c.limiter = AttemptLimiter::new(2, 1000);
    for _ in 0..2 {
        c.handle("ip", 0, b"GET /health HTTP/1.1\r\n\r\n");
    }
    assert!(text(&c.handle("ip", 1, b"GET /health HTTP/1.1\r\n\r\n")).starts_with("HTTP/1.1 429"));
}

#[test]
fn serves_over_a_real_socket() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let client = std::thread::spawn(move || {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).expect("connect");
        s.write_all(b"GET /health HTTP/1.1\r\nHost: x\r\n\r\n")
            .expect("write");
        let mut out = String::new();
        s.read_to_string(&mut out).expect("read");
        out
    });
    serve_one(&listener, &mut console(), 0).expect("serve");
    assert!(client.join().expect("join").contains("\"status\":\"ok\""));
}

#[derive(Debug)]
struct Fixed;

impl solar_domain::Entropy for Fixed {
    fn fill(&self, buf: &mut [u8]) -> solar_domain::SolarResult<()> {
        for (i, b) in buf.iter_mut().enumerate() {
            *b = u8::try_from(i).unwrap_or(0).wrapping_mul(7).wrapping_add(3);
        }
        Ok(())
    }
}

#[derive(Debug)]
struct Stub;

impl NodeSource for Stub {
    fn nodes_json(&self) -> String {
        r#"{"nodes":[]}"#.to_owned()
    }
}

#[derive(Debug)]
struct StubWidgets;

impl crate::WidgetSource for StubWidgets {
    fn widgets_json(&self, now_ms: u64) -> String {
        format!(r#"{{"now_ms":{now_ms},"widgets":[]}}"#)
    }

    fn data_json(&self, now_ms: u64) -> String {
        format!(r#"{{"now_ms":{now_ms}}}"#)
    }
}

#[derive(Debug)]
struct StubAssets;

impl crate::AssetSource for StubAssets {
    fn asset(&self, path: &str) -> Option<crate::Asset> {
        (path == "/").then_some(crate::Asset {
            content_type: "text/html; charset=utf-8",
            body: "<p>ok</p>",
        })
    }
}

#[derive(Debug)]
struct StubExt;

impl crate::ApiExtension for StubExt {
    fn handle(
        &mut self,
        request: &crate::Request,
        session_user: Option<&str>,
        _peer: &str,
        _now_ms: u64,
    ) -> Option<crate::ApiReply> {
        match request.path.as_str() {
            "/api/webauthn/login/finish" => Some(crate::ApiReply {
                status: if request.body == b"ok" { 200 } else { 401 },
                body: r#"{"ok":true}"#.to_owned(),
                grant_session: true,
                subject: Some("u1".to_owned()),
                revoke: None,
            }),
            "/api/webauthn/register/begin" => Some(crate::ApiReply {
                status: if session_user == Some("u1") { 200 } else { 401 },
                body: r#"{"challenge":"x"}"#.to_owned(),
                grant_session: false,
                subject: None,
                revoke: None,
            }),
            _ => None,
        }
    }
}

fn admin() -> AdminConsole {
    AdminConsole {
        inner: console(),
        auth: AdminAuth::new(),
        nodes: Box::new(Stub),
        widgets: Box::new(StubWidgets),
        assets: Box::new(StubAssets),
        entropy: Box::new(Fixed),
        ext: Box::new(StubExt),
    }
}

fn login(c: &mut AdminConsole, now: u64) -> String {
    let raw = text(&c.handle(
        "ip",
        now,
        b"POST /api/webauthn/login/finish HTTP/1.1\r\nContent-Length: 2\r\n\r\nok",
    ));
    assert!(raw.starts_with("HTTP/1.1 200"), "{raw}");
    raw.split("\"session\":\"")
        .nth(1)
        .and_then(|r| r.split('"').next())
        .expect("session")
        .to_owned()
}

#[test]
fn extension_can_grant_a_session_and_see_session_state() {
    let mut c = admin();
    let denied = text(&c.handle(
        "ip",
        0,
        b"POST /api/webauthn/login/finish HTTP/1.1\r\nContent-Length: 2\r\n\r\nno",
    ));
    assert!(denied.starts_with("HTTP/1.1 401"));
    let anon = text(&c.handle(
        "ip",
        0,
        b"POST /api/webauthn/register/begin HTTP/1.1\r\n\r\n",
    ));
    assert!(anon.starts_with("HTTP/1.1 401"));
    let session = login(&mut c, 1);
    let req = format!("POST /api/webauthn/register/begin HTTP/1.1\r\nX-Session: {session}\r\n\r\n");
    assert!(text(&c.handle("ip", 2, req.as_bytes())).starts_with("HTTP/1.1 200"));
}

#[test]
fn request_body_is_parsed_and_bounded() {
    let raw = b"POST /api/x HTTP/1.1\r\nContent-Length: 3\r\n\r\nabcEXTRA";
    assert_eq!(parse_request(raw).expect("req").body, b"abc");
    assert!(parse_request(b"POST /api/x HTTP/1.1\r\nContent-Length: 9\r\n\r\nabc").is_err());
    let huge = format!(
        "POST /api/x HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
        MAX_BODY_BYTES + 1
    );
    assert!(parse_request(huge.as_bytes()).is_err());
}

#[test]
fn login_route_issues_widgets_access() {
    let mut c = admin();
    let session = login(&mut c, 1);
    let req = format!("GET /api/widgets HTTP/1.1\r\nX-Session: {session}\r\n\r\n");
    assert!(text(&c.handle("ip", 2, req.as_bytes())).contains("\"widgets\""));
    let data = format!("GET /api/data HTTP/1.1\r\nX-Session: {session}\r\n\r\n");
    assert!(text(&c.handle("ip", 2, data.as_bytes())).contains("now_ms"));
    assert!(
        text(&c.handle("ip", 2, b"GET /api/widgets HTTP/1.1\r\n\r\n")).starts_with("HTTP/1.1 401")
    );
}

#[test]
fn static_assets_are_served_with_their_type() {
    let mut c = admin();
    let page = text(&c.handle("ip", 0, b"GET / HTTP/1.1\r\n\r\n"));
    assert!(
        page.starts_with("HTTP/1.1 200")
            && page.contains("text/html")
            && page.contains("<p>ok</p>")
    );
    assert!(text(&c.handle("ip", 0, b"GET /nope HTTP/1.1\r\n\r\n")).starts_with("HTTP/1.1 404"));
}

#[test]
fn node_list_needs_a_logged_in_session() {
    let mut c = admin();
    let anon = text(&c.handle("ip", 0, b"GET /api/nodes HTTP/1.1\r\n\r\n"));
    assert!(anon.starts_with("HTTP/1.1 401"));
    let token = login(&mut c, 1);
    let ok = format!("GET /api/nodes HTTP/1.1\r\nX-Session: {token}\r\n\r\n");
    let reply = text(&c.handle("ip", 2, ok.as_bytes()));
    assert!(reply.starts_with("HTTP/1.1 200") && reply.contains("\"nodes\""));
    assert!(text(&c.handle("ip", 20 * 60 * 1000, ok.as_bytes())).starts_with("HTTP/1.1 401"));
    c.auth.logout(&token);
    assert!(!c.auth.valid(&token, 3));
    assert!(text(&c.handle("ip", 3, b"GET /health HTTP/1.1\r\n\r\n")).starts_with("HTTP/1.1 200"));
}

#[test]
fn revoking_a_subject_ends_its_sessions() {
    let mut c = admin();
    let session = login(&mut c, 1);
    assert!(c.auth.valid(&session, 2));
    c.auth.revoke_subject("u1");
    assert!(!c.auth.valid(&session, 2));
}

#[test]
fn every_route_is_rate_limited_per_peer() {
    let mut c = admin();
    c.inner.limiter = AttemptLimiter::new(5, 1000);
    let get = b"GET /api/data HTTP/1.1\r\nHost: x\r\n\r\n";
    let statuses: Vec<u16> = (0..8)
        .map(|_| {
            let reply = c.handle("10.0.0.1", 1, get);
            String::from_utf8_lossy(&reply)[9..12]
                .parse()
                .expect("status")
        })
        .collect();
    assert_eq!(&statuses[..5], &[401; 5]);
    assert_eq!(&statuses[5..], &[429; 3]);
    let other = c.handle("10.0.0.2", 1, get);
    assert!(String::from_utf8_lossy(&other).contains(" 401 "));
    let later = c.handle("10.0.0.1", 2000, get);
    assert!(String::from_utf8_lossy(&later).contains(" 401 "));
    let asset = c.handle("10.0.0.3", 1, b"GET / HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(String::from_utf8_lossy(&asset).contains(" 200 "));
}
