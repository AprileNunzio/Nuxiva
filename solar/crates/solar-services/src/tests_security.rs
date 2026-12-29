use std::sync::{Arc, Mutex};

use crate::tests::{ADMIN, N1, build, grant, linked, post_to, sign};
use crate::*;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % (n.max(1) as u64)) as usize
    }
}

fn status_of(app: &Arc<Mutex<WebApp>>, head: &[u8], body: &[u8]) -> u16 {
    app.lock()
        .expect("lock")
        .handle("10.9.9.9", head, body)
        .status
}

const VALID: [u16; 11] = [200, 303, 400, 401, 403, 404, 421, 422, 429, 500, 503];

#[test]
fn random_and_mutated_requests_never_panic_and_never_succeed_unauthenticated() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = linked(dir.path());
    let seed = b"POST /enter HTTP/1.1\r\nHost: 192.168.86.142:8081\r\nOrigin: https://192.168.86.142:8080\r\nContent-Length: 5\r\n\r\n";
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for round in 0..4000 {
        let mut head = seed.to_vec();
        for _ in 0..=rng.below(6) {
            if head.is_empty() {
                break;
            }
            let at = rng.below(head.len());
            match rng.below(4) {
                0 => head[at] = (rng.next() & 0xff) as u8,
                1 => {
                    head.remove(at);
                }
                2 => head.insert(at, (rng.next() & 0xff) as u8),
                _ => head.truncate(at.max(1)),
            }
        }
        if round % 4 == 0 {
            head = (0..rng.below(300))
                .map(|_| (rng.next() & 0xff) as u8)
                .collect();
        }
        let status = status_of(&app, &head, b"token=abc");
        assert!(VALID.contains(&status), "{status}");
        assert_ne!(status, 303, "mutated request must not open a session");
    }
}

#[test]
fn random_tokens_never_verify() {
    let mut rng = Rng(42);
    let mut verifier = Handoff::new([5u8; 32]);
    let good = sign(5, Kind::Grant, "ana", N1, 61_000);
    for _ in 0..20_000 {
        let len = rng.below(200);
        let text: String = (0..len)
            .map(|_| {
                char::from(
                    b"0123456789abcdefv.xyz{}\""
                        .get(rng.below(24))
                        .copied()
                        .unwrap_or(b'0'),
                )
            })
            .collect();
        assert!(verifier.verify(&text, 1_000).is_err());
    }
    let mut bytes = good.clone().into_bytes();
    for i in 0..bytes.len() {
        let original = bytes[i];
        bytes[i] = if original == b'0' { b'1' } else { b'0' };
        let mutated = String::from_utf8(bytes.clone()).expect("utf8");
        if mutated != good {
            assert!(
                Handoff::new([5u8; 32]).verify(&mutated, 1_000).is_err(),
                "byte {i}"
            );
        }
        bytes[i] = original;
    }
    assert!(Handoff::new([5u8; 32]).verify(&good, 1_000).is_ok());
}

#[test]
fn path_traversal_and_odd_paths_are_refused() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = build(dir.path());
    for path in [
        "/../../etc/passwd",
        "/%2e%2e/%2e%2e/etc/passwd",
        "/solar.css/../master.key",
        "//etc/passwd",
        "/master.key",
        "/accounts.json",
        "/audit.log",
        "/backups/x.nsb",
        "/health?x=1",
        "/\\..\\secret",
        "/solar.css%00.png",
    ] {
        let head = format!("GET {path} HTTP/1.1\r\nHost: 192.168.86.142:8081\r\n\r\n");
        let status = status_of(&app, head.as_bytes(), b"");
        assert!(matches!(status, 400 | 404), "{path} -> {status}");
    }
}

#[test]
fn host_header_spoofing_and_smuggling_are_refused() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = Arc::new(Mutex::new(
        Arc::try_unwrap(build(dir.path()))
            .expect("u")
            .into_inner()
            .expect("i")
            .with_hosts(vec!["192.168.86.142".to_owned()]),
    ));
    let cases = [
        ("Host: evil.example:8081\r\n", 421),
        ("Host: 192.168.86.142@evil.example:8081\r\n", 421),
        ("Host: evil.example\r\nHost: 192.168.86.142:8081\r\n", 400),
        ("Host: 192.168.86.142:8081\r\nHost: evil.example\r\n", 400),
        (
            "Host: 192.168.86.142:8081\r\nX-Forwarded-Host: evil.example\r\n",
            200,
        ),
        (
            "Host: 192.168.86.142:8081\r\nTransfer-Encoding: chunked\r\n",
            400,
        ),
        (
            "Host: 192.168.86.142:8081\r\nContent-Length: 1\r\nContent-Length: 2\r\n",
            400,
        ),
        ("Host: 192.168.86.142:8081\r\nX-A: b\x01c\r\n", 400),
        ("", 421),
    ];
    for (headers, expected) in cases {
        let head = format!("GET /health HTTP/1.1\r\n{headers}\r\n");
        assert_eq!(
            status_of(&app, head.as_bytes(), b""),
            expected,
            "{headers:?}"
        );
    }
}

#[test]
fn csrf_and_origin_rules_hold_for_state_changing_requests() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = linked(dir.path());
    assert_eq!(grant(&app, "nunzio", N1), 200);
    let body = format!(
        "token={}",
        sign(
            5,
            Kind::Enter,
            "nunzio",
            "00112233445566778899aabbccddee31",
            61_000
        )
    );
    let (status, text) = post_to(&app, "/enter", Some(ADMIN), &body);
    assert_eq!(status, 303);
    let jar = text
        .lines()
        .find(|l| l.starts_with("Set-Cookie: "))
        .and_then(|l| l.trim_start_matches("Set-Cookie: ").split(';').next())
        .expect("cookie")
        .to_owned();
    let logout = |origin: &str, extra: &str, csrf: &str| {
        let body = format!("csrf={csrf}");
        let head = format!(
            "POST /logout HTTP/1.1\r\nHost: 192.168.86.142:8081\r\n{origin}Cookie: {jar}\r\n{extra}Content-Length: {}\r\n\r\n",
            body.len()
        );
        status_of(&app, head.as_bytes(), body.as_bytes())
    };
    assert_eq!(logout("", "", "x"), 403);
    assert_eq!(
        logout("Origin: https://evil.example:8081\r\n", "", "x"),
        403
    );
    assert_eq!(logout("Origin: null\r\n", "", "x"), 403);
    assert_eq!(
        logout("Origin: https://192.168.86.142:8081\r\n", "", "forged"),
        403
    );
    assert_eq!(logout("", "Sec-Fetch-Site: cross-site\r\n", "x"), 403);
    assert_eq!(logout("", "Sec-Fetch-Site: same-site\r\n", "x"), 403);
}

#[test]
fn injection_payloads_are_neither_reflected_nor_accepted() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = build(dir.path());
    for (index, payload) in [
        "%27%20OR%201%3D1--",
        "%3Cscript%3Ealert(1)%3C%2Fscript%3E",
        "..%2F..%2Fetc%2Fpasswd",
        "%0d%0aSet-Cookie%3A%20x%3Dy",
        "%00",
        "%7B%7B7*7%7D%7D",
        "%24%7Bjndi%3Aldap%3A%2F%2Fx%7D",
    ]
    .into_iter()
    .enumerate()
    {
        let body = format!("user={payload}&password={payload}");
        let head = format!(
            "POST /login HTTP/1.1\r\nHost: 192.168.86.142:8081\r\nOrigin: https://192.168.86.142:8081\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        let reply = app.lock().expect("lock").handle(
            &format!("10.8.8.{index}"),
            head.as_bytes(),
            body.as_bytes(),
        );
        assert!(matches!(reply.status, 400 | 401), "{payload}");
        let text = String::from_utf8_lossy(&reply.render()).into_owned();
        assert!(
            !text.contains("<script>alert") && !text.contains("jndi") && !text.contains("OR 1=1")
        );
        assert!(!text.to_ascii_lowercase().contains("set-cookie: x=y"));
    }
}

#[test]
fn oversized_input_is_bounded() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = build(dir.path());
    let big_head = format!(
        "GET / HTTP/1.1\r\nHost: 192.168.86.142:8081\r\nX-A: {}\r\n\r\n",
        "a".repeat(9000)
    );
    assert_eq!(status_of(&app, big_head.as_bytes(), b""), 400);
    let head =
        "POST /login HTTP/1.1\r\nHost: 192.168.86.142:8081\r\nContent-Length: 999999\r\n\r\n";
    assert_eq!(status_of(&app, head.as_bytes(), b""), 400);
}
