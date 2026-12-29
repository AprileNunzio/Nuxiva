use std::sync::{Arc, Mutex};

use crate::tests::{ADMIN, N1, N2, N3, N4, N5, build, grant, linked, post_to, sign};
use crate::*;

fn login(app: &Arc<Mutex<WebApp>>, peer: &str, password: &str, cookie: &str) -> (u16, String) {
    let body = format!("user=nunzio&password={password}");
    let head = format!(
        "POST /login HTTP/1.1\r\nHost: 192.168.86.142:8081\r\nOrigin: https://192.168.86.142:8081\r\n{cookie}Content-Length: {}\r\n\r\n",
        body.len()
    );
    let reply = app
        .lock()
        .expect("lock")
        .handle(peer, head.as_bytes(), body.as_bytes());
    (
        reply.status,
        String::from_utf8_lossy(&reply.render()).into_owned(),
    )
}

fn cookie_of(text: &str) -> String {
    text.lines()
        .find(|l| l.starts_with("Set-Cookie: "))
        .and_then(|l| l.trim_start_matches("Set-Cookie: ").split(';').next())
        .expect("cookie")
        .to_owned()
}

#[test]
fn account_locks_after_repeated_failures_from_any_address() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = build(dir.path());
    for i in 0..5 {
        let peer = format!("10.0.0.{i}");
        assert_eq!(login(&app, &peer, "wrong-password-1", "").0, 401);
    }
    let (status, text) = login(&app, "10.0.9.9", "correct-horse-battery", "");
    assert_eq!(status, 429);
    assert!(text.contains("temporarily locked"));
}

#[test]
fn success_clears_the_failure_count() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = build(dir.path());
    for round in 0..3 {
        for i in 0..4 {
            let peer = format!("10.1.{round}.{i}");
            assert_eq!(login(&app, &peer, "wrong-password-1", "").0, 401);
        }
        let peer = format!("10.2.{round}.1");
        assert_eq!(login(&app, &peer, "correct-horse-battery", "").0, 303);
    }
}

#[test]
fn login_replaces_the_previous_session_cookie() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = build(dir.path());
    let (_, first) = login(&app, "10.0.0.1", "correct-horse-battery", "");
    let old = cookie_of(&first);
    let (_, second) = login(
        &app,
        "10.0.0.2",
        "correct-horse-battery",
        &format!("Cookie: {old}\r\n"),
    );
    let new = cookie_of(&second);
    assert_ne!(old, new);
    let head = format!(
        "GET / HTTP/1.1\r\nHost: 192.168.86.142:8081\r\nCookie: {old}\r\nAccept-Language: en\r\n\r\n"
    );
    let reply = app
        .lock()
        .expect("lock")
        .handle("10.0.0.3", head.as_bytes(), b"");
    assert!(String::from_utf8_lossy(&reply.render()).contains("Sign in"));
}

#[test]
fn a_user_keeps_at_most_three_sessions_and_the_oldest_is_dropped() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = linked(dir.path());
    assert_eq!(grant(&app, "nunzio", N1), 200);
    let mut cookies = Vec::new();
    for nonce in [N2, N3, N4, N5] {
        let body = format!("token={}", sign(5, Kind::Enter, "nunzio", nonce, 61_000));
        let (status, text) = post_to(&app, "/enter", Some(ADMIN), &body);
        assert_eq!(status, 303);
        cookies.push(cookie_of(&text));
    }
    let alive = |cookie: &str| {
        let head = format!(
            "GET / HTTP/1.1\r\nHost: 192.168.86.142:8081\r\nCookie: {cookie}\r\nAccept-Language: en\r\n\r\n"
        );
        let reply = app
            .lock()
            .expect("lock")
            .handle("10.0.0.4", head.as_bytes(), b"");
        String::from_utf8_lossy(&reply.render()).contains("Welcome")
    };
    assert!(!alive(&cookies[0]));
    assert!(alive(&cookies[1]) && alive(&cookies[2]) && alive(&cookies[3]));
}

#[test]
fn sessions_expire_quickly_when_idle() {
    use crate::sessions::{IDLE_MS, SessionStore};
    use solar_domain::testing::CounterEntropy;
    let mut store = SessionStore::new([1u8; 32]);
    let entropy = CounterEntropy::default();
    let started = store.start("u", "u", 0, &entropy).expect("start");
    assert!(store.touch(&started.token, IDLE_MS - 1).is_some());
    assert!(store.touch(&started.token, IDLE_MS * 2).is_none());
}
