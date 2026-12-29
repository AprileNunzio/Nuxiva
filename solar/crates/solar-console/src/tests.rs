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
