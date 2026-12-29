use std::sync::{Arc, Mutex};

use crate::tests::{ADMIN, N1, N2, N3, N4, N5, build, grant, linked, post_to, sign};
use crate::*;

#[test]
fn only_a_granted_user_enters_and_only_once() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = linked(dir.path());
    let enter_token =
        |nonce: &str| format!("token={}", sign(5, Kind::Enter, "nunzio", nonce, 61_000));
    assert_eq!(
        post_to(&app, "/enter", Some(ADMIN), &enter_token(N1)).0,
        401
    );
    assert_eq!(grant(&app, "nunzio", N2), 200);
    let (status, text) = post_to(&app, "/enter", Some(ADMIN), &enter_token(N3));
    assert_eq!(status, 303);
    assert!(text.contains("Set-Cookie: __Host-solar="));
    assert_eq!(
        post_to(&app, "/enter", Some(ADMIN), &enter_token(N3)).0,
        401
    );
    assert_eq!(
        post_to(
            &app,
            "/enter",
            Some("https://evil.example:8080"),
            &enter_token(N4)
        )
        .0,
        403
    );
    assert_eq!(
        post_to(
            &app,
            "/enter",
            Some("https://192.168.86.142:443"),
            &enter_token(N4)
        )
        .0,
        403
    );
    assert_eq!(post_to(&app, "/enter", None, &enter_token(N4)).0, 403);
}

#[test]
fn revoke_closes_sessions_at_once_and_blocks_new_entries() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = linked(dir.path());
    assert_eq!(grant(&app, "nunzio", N1), 200);
    let body = format!("token={}", sign(5, Kind::Enter, "nunzio", N2, 61_000));
    let (_, text) = post_to(&app, "/enter", Some(ADMIN), &body);
    let jar = text
        .lines()
        .find(|l| l.starts_with("Set-Cookie: "))
        .and_then(|l| l.trim_start_matches("Set-Cookie: ").split(';').next())
        .expect("cookie")
        .to_owned();
    let home = |app: &Arc<Mutex<WebApp>>| {
        let head = format!(
            "GET / HTTP/1.1\r\nHost: 192.168.86.142:8081\r\nCookie: {jar}\r\nAccept-Language: en\r\n\r\n"
        );
        let reply = app
            .lock()
            .expect("lock")
            .handle("10.0.0.8", head.as_bytes(), b"");
        String::from_utf8_lossy(&reply.render()).into_owned()
    };
    assert!(home(&app).contains("Welcome"));
    let revoke = sign(5, Kind::Revoke, "nunzio", N3, 61_000);
    let (status, text) = post_to(&app, "/link/command", None, &revoke);
    assert_eq!(status, 200);
    assert!(text.contains(r#""closed":1"#));
    assert!(home(&app).contains("Sign in"));
    let again = format!("token={}", sign(5, Kind::Enter, "nunzio", N4, 61_000));
    assert_eq!(post_to(&app, "/enter", Some(ADMIN), &again).0, 401);
}

#[test]
fn commands_reject_forgery_replay_expiry_and_wrong_kind() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = linked(dir.path());
    let good = sign(5, Kind::Grant, "ana", N1, 61_000);
    assert_eq!(post_to(&app, "/link/command", None, &good).0, 200);
    assert_eq!(post_to(&app, "/link/command", None, &good).0, 401);
    assert_eq!(
        post_to(
            &app,
            "/link/command",
            None,
            &sign(6, Kind::Grant, "ana", N2, 61_000)
        )
        .0,
        401
    );
    assert_eq!(
        post_to(
            &app,
            "/link/command",
            None,
            &sign(5, Kind::Grant, "ana", N3, 500)
        )
        .0,
        401
    );
    assert_eq!(
        post_to(
            &app,
            "/link/command",
            None,
            &sign(5, Kind::Grant, "ana", N4, 4_000_000)
        )
        .0,
        401
    );
    assert_eq!(
        post_to(
            &app,
            "/link/command",
            None,
            &sign(5, Kind::Enter, "ana", N5, 61_000)
        )
        .0,
        400
    );
    assert_eq!(
        post_to(
            &app,
            "/link/command",
            None,
            &sign(5, Kind::Grant, "a b", N5, 61_000)
        )
        .0,
        401
    );
    assert_eq!(post_to(&app, "/link/command", None, "").0, 401);
}

#[test]
fn without_a_link_key_nothing_is_accepted() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = build(dir.path());
    let token = sign(5, Kind::Grant, "ana", N1, 61_000);
    assert_eq!(post_to(&app, "/link/command", None, &token).0, 401);
    let body = format!("token={}", sign(5, Kind::Enter, "ana", N2, 61_000));
    assert_eq!(post_to(&app, "/enter", Some(ADMIN), &body).0, 401);
}

#[test]
fn tokens_from_the_python_signer_are_accepted() {
    let token = "v1.7b22617564223a22736f6c6172222c22657870223a36313030302c226b223a226772616e74222c226e223a223030313132323333343435353636373738383939616162626363646465656666222c226e616d65223a22616e61222c22756964223a22616e61227d.6449d6c2594b1976452b69de0462ed448b14f1a69125e2c3d57125f35807f9e0";
    let mut verifier = Handoff::new([7u8; 32]);
    let claims = verifier.verify(token, 1_000).expect("verified");
    assert_eq!((claims.k, claims.uid.as_str()), (Kind::Grant, "ana"));
    assert!(verifier.verify(token, 1_000).is_err());
}
