use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use solar_domain::testing::{CounterEntropy, FixedClock};

use crate::*;

pub(crate) fn entropy() -> Arc<CounterEntropy> {
    Arc::new(CounterEntropy::default())
}

pub(crate) fn build(dir: &std::path::Path) -> Arc<Mutex<WebApp>> {
    let spec = spec_of(ServiceId::Solar);
    let keys = ServiceKeys::derive(spec, &[7u8; 32]);
    let mut accounts = AccountStore::open(dir, entropy().as_ref()).expect("accounts");
    accounts
        .set_password("nunzio", "correct-horse-battery", entropy().as_ref())
        .expect("password");
    Arc::new(Mutex::new(WebApp::new(
        spec,
        &keys,
        accounts,
        Arc::new(FixedClock::new(1_000)),
        entropy(),
    )))
}

fn tls_material(dir: &std::path::Path) -> (Arc<rustls::ServerConfig>, Vec<u8>) {
    init_pki(dir, &["127.0.0.1".to_owned(), "localhost".to_owned()]).expect("pki");
    let cert = std::fs::read(dir.join(CERT_FILE)).expect("cert");
    let key = std::fs::read(dir.join(KEY_FILE)).expect("key");
    let ca = std::fs::read(dir.join(CA_FILE)).expect("ca");
    (server_config(&cert, &key).expect("config"), ca)
}

#[allow(deprecated)]
fn client(ca: &[u8], versions: &[&'static rustls::SupportedProtocolVersion]) -> Arc<ClientConfig> {
    let mut roots = RootCertStore::empty();
    for cert in CertificateDer::pem_slice_iter(ca) {
        roots.add(cert.expect("pem")).expect("root");
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    Arc::new(
        ClientConfig::builder_with_provider(provider)
            .with_protocol_versions(versions)
            .expect("versions")
            .with_root_certificates(roots)
            .with_no_client_auth(),
    )
}

fn exchange(
    config: Arc<rustls::ServerConfig>,
    app: Arc<Mutex<WebApp>>,
    client_config: Arc<ClientConfig>,
    request: &str,
) -> Option<String> {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    let handle = std::thread::spawn(move || serve_one(&listener, &config, &app));
    let name = ServerName::try_from("127.0.0.1").expect("name");
    let connection = ClientConnection::new(client_config, name).expect("client");
    let mut stream = StreamOwned::new(connection, TcpStream::connect(addr).expect("connect"));
    let mut reply = Vec::new();
    let outcome = stream
        .write_all(request.as_bytes())
        .and_then(|()| stream.read_to_end(&mut reply).map(|_| ()));
    let _ = handle.join();
    outcome
        .ok()
        .map(|()| String::from_utf8_lossy(&reply).into_owned())
}

fn post(path: &str, port: u16, cookie: Option<&str>, body: &str) -> String {
    let jar = cookie.map_or_else(String::new, |c| format!("Cookie: {c}\r\n"));
    format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: https://127.0.0.1:{port}\r\n{jar}Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

#[test]
fn services_are_independent() {
    let specs = catalog();
    verify_independence(&specs).expect("independent");
    assert_eq!(specs.map(|s| s.port), [80, 8080, 8081]);
    let mut clash = specs;
    clash[2].port = 8080;
    assert!(verify_independence(&clash).is_err());
    let mut cookie = specs;
    cookie[1].cookie = cookie[2].cookie;
    assert!(verify_independence(&cookie).is_err());
    let mut domain = specs;
    domain[0].key_domain = domain[2].key_domain;
    assert!(verify_independence(&domain).is_err());
    let mut dir = specs;
    dir[0].data_dir = dir[1].data_dir;
    assert!(verify_independence(&dir).is_err());
    let mut plain = specs;
    plain[2].cookie = "solar";
    assert!(verify_independence(&plain).is_err());
}

#[test]
fn keys_differ_per_service_and_purpose() {
    let master = [3u8; 32];
    let [a, b, c] = catalog().map(|s| ServiceKeys::derive(s, &master));
    let all = [a.csrf, a.session, b.csrf, b.session, c.csrf, c.session];
    for (i, left) in all.iter().enumerate() {
        for right in all.iter().skip(i + 1) {
            assert_ne!(left, right);
        }
    }
}

#[test]
fn translations_cover_every_locale() {
    for key in i18n_keys() {
        for locale in locales() {
            assert!(!text(locale, key).is_empty(), "{key}");
        }
    }
    assert_eq!(Locale::pick(Some("fr-CH,fr;q=0.9")), Locale::Fr);
    assert_eq!(Locale::pick(Some("de")), Locale::En);
}

#[test]
fn login_flow_over_tls13() {
    let dir = tempfile::tempdir().expect("tmp");
    let (config, ca) = tls_material(&dir.path().join("tls"));
    let app = build(dir.path());
    let tls13 = client(&ca, &[&rustls::version::TLS13]);
    let page = exchange(
        config.clone(),
        app.clone(),
        tls13.clone(),
        "GET / HTTP/1.1\r\nHost: 127.0.0.1:8081\r\nAccept-Language: it\r\n\r\n",
    )
    .expect("page");
    assert!(page.contains("Accedi") && page.contains("Strict-Transport-Security"));
    assert!(!page.contains("<style"));
    let css = exchange(
        config.clone(),
        app.clone(),
        tls13.clone(),
        "GET /solar.css HTTP/1.1\r\nHost: 127.0.0.1:8081\r\n\r\n",
    )
    .expect("css");
    assert!(css.contains("text/css"));
    let bad = exchange(
        config.clone(),
        app.clone(),
        tls13.clone(),
        &post(
            "/login",
            8081,
            None,
            "user=nunzio&password=wrong-password-1",
        ),
    )
    .expect("bad");
    assert!(bad.starts_with("HTTP/1.1 401"));
    let good = exchange(
        config.clone(),
        app.clone(),
        tls13.clone(),
        &post(
            "/login",
            8081,
            None,
            "user=nunzio&password=correct-horse-battery",
        ),
    )
    .expect("good");
    assert!(good.starts_with("HTTP/1.1 303"));
    let set = good
        .lines()
        .find(|l| l.starts_with("Set-Cookie: "))
        .expect("cookie");
    assert!(set.contains("__Host-solar=") && set.contains("Secure") && set.contains("HttpOnly"));
    assert!(set.contains("SameSite=Strict") && set.contains("Path=/") && !set.contains("Domain"));
    let jar = set
        .trim_start_matches("Set-Cookie: ")
        .split(';')
        .next()
        .expect("pair");
    let home = exchange(
        config.clone(),
        app.clone(),
        tls13.clone(),
        &format!(
            "GET / HTTP/1.1\r\nHost: 127.0.0.1:8081\r\nCookie: {jar}\r\nAccept-Language: en\r\n\r\n"
        ),
    )
    .expect("home");
    assert!(home.contains("Welcome to Nuxiva Solar") && home.contains("nunzio"));
    let no_csrf = exchange(
        config.clone(),
        app.clone(),
        tls13.clone(),
        &post("/logout", 8081, Some(jar), "csrf=forged"),
    )
    .expect("logout");
    assert!(no_csrf.starts_with("HTTP/1.1 403"));
    let foreign = exchange(
        config,
        app,
        tls13,
        &post(
            "/login",
            8081,
            None,
            "user=nunzio&password=correct-horse-battery",
        )
        .replace("https://127.0.0.1:8081", "https://evil.example"),
    )
    .expect("foreign");
    assert!(foreign.starts_with("HTTP/1.1 403"));
}

#[test]
fn other_service_cookie_is_not_a_session() {
    let dir = tempfile::tempdir().expect("tmp");
    let (config, ca) = tls_material(&dir.path().join("tls"));
    let app = build(dir.path());
    let tls13 = client(&ca, &[&rustls::version::TLS13]);
    let page = exchange(
        config,
        app,
        tls13,
        "GET / HTTP/1.1\r\nHost: 127.0.0.1:8081\r\nCookie: __Host-nuxiva-admin=abc\r\nAccept-Language: en\r\n\r\n",
    )
    .expect("page");
    assert!(page.contains("Sign in") && !page.contains("Welcome"));
}

#[test]
fn tls12_and_plain_http_are_refused() {
    let dir = tempfile::tempdir().expect("tmp");
    let (config, ca) = tls_material(&dir.path().join("tls"));
    let app = build(dir.path());
    let old = client(&ca, &[&rustls::version::TLS12]);
    assert!(exchange(config.clone(), app.clone(), old, "GET / HTTP/1.1\r\n\r\n").is_none());
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    let handle = std::thread::spawn(move || serve_one(&listener, &config, &app));
    let mut plain = TcpStream::connect(addr).expect("connect");
    plain
        .write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n")
        .expect("write");
    let mut reply = Vec::new();
    let _ = plain.read_to_end(&mut reply);
    assert!(!String::from_utf8_lossy(&reply).contains("HTTP/1.1 200"));
    assert!(handle.join().expect("join").is_err());
}

#[test]
fn login_attempts_are_limited() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = build(dir.path());
    let head = |body: &str| {
        let text = post("/login", 8081, None, body);
        let at = text.find("\r\n\r\n").expect("split") + 4;
        (text[..at].to_owned(), text[at..].to_owned())
    };
    let (h, b) = head("user=nunzio&password=wrong-password-1");
    let mut last = 0;
    for _ in 0..7 {
        last = app
            .lock()
            .expect("lock")
            .handle("10.0.0.9", h.as_bytes(), b.as_bytes())
            .status;
    }
    assert_eq!(last, 429);
}

#[test]
fn passwords_are_hashed_and_policy_enforced() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut store = AccountStore::open(dir.path(), entropy().as_ref()).expect("open");
    assert!(
        store
            .set_password("a b", "long-enough-password", entropy().as_ref())
            .is_err()
    );
    assert!(
        store
            .set_password("ok", "short", entropy().as_ref())
            .is_err()
    );
    store
        .set_password("ok", "long-enough-password", entropy().as_ref())
        .expect("set");
    let raw = std::fs::read_to_string(dir.path().join("accounts.json")).expect("file");
    assert!(raw.contains("$argon2id$") && !raw.contains("long-enough-password"));
    assert!(store.verify("ok", "long-enough-password").is_ok());
    assert!(store.verify("ok", "other-password-12").is_err());
    assert!(store.verify("ghost", "long-enough-password").is_err());
}

#[test]
fn bind_policy_keeps_private_networks_only() {
    use solar_console::BindPolicy;
    let policy = BindPolicy {
        port: 8081,
        allow_public: false,
    };
    assert!(
        policy
            .check("192.168.86.142:8081".parse().expect("addr"))
            .is_ok()
    );
    assert!(policy.check("0.0.0.0:8081".parse().expect("addr")).is_err());
    assert!(policy.check("8.8.8.8:8081".parse().expect("addr")).is_err());
}

fn exchange_app(app: &Arc<Mutex<WebApp>>, head: &str, body: &str) -> u16 {
    app.lock()
        .expect("lock")
        .handle("10.0.0.5", head.as_bytes(), body.as_bytes())
        .status
}

#[test]
fn origin_rules_for_navigation_and_forms() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = build(dir.path());
    let body = "user=nunzio&password=correct-horse-battery";
    let form = |extra: &str| {
        format!(
            "POST /login HTTP/1.1\r\nHost: 192.168.86.142:8081\r\n{extra}Content-Length: {}\r\n\r\n",
            body.len()
        )
    };
    let nav = "GET / HTTP/1.1\r\nHost: 192.168.86.142:8081\r\nSec-Fetch-Site: none\r\n\r\n";
    assert_eq!(exchange_app(&app, nav, ""), 200);
    let same = form("Origin: https://192.168.86.142:8081\r\n");
    assert_eq!(exchange_app(&app, &same, body), 303);
    let fetch = form("Sec-Fetch-Site: same-origin\r\n");
    assert_eq!(exchange_app(&app, &fetch, body), 303);
    for extra in [
        "Origin: null\r\n",
        "Origin: http://192.168.86.142:8081\r\n",
        "Origin: https://evil.example\r\n",
        "Sec-Fetch-Site: cross-site\r\n",
        "",
    ] {
        assert_eq!(exchange_app(&app, &form(extra), body), 403, "{extra}");
    }
}

#[test]
fn responses_keep_same_origin_referrer_policy_for_forms() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = build(dir.path());
    let reply = app
        .lock()
        .expect("lock")
        .handle("10.0.0.6", b"GET / HTTP/1.1\r\nHost: x:8081\r\n\r\n", b"")
        .render();
    let text = String::from_utf8_lossy(&reply).into_owned();
    assert!(text.contains("Referrer-Policy: same-origin"));
    assert!(!text.contains("no-referrer"));
}

#[test]
fn unknown_hosts_are_refused_when_names_are_configured() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = build(dir.path());
    let restricted = Arc::new(Mutex::new(
        Arc::try_unwrap(app)
            .expect("unique")
            .into_inner()
            .expect("inner")
            .with_hosts(vec!["192.168.86.142".to_owned()]),
    ));
    let good = "GET / HTTP/1.1\r\nHost: 192.168.86.142:8081\r\n\r\n";
    let bad = "GET / HTTP/1.1\r\nHost: evil.example:8081\r\n\r\n";
    assert_eq!(exchange_app(&restricted, good, ""), 200);
    assert_eq!(exchange_app(&restricted, bad, ""), 421);
}

pub(crate) const ADMIN: &str = "https://192.168.86.142:8080";
pub(crate) const N1: &str = "00112233445566778899aabbccddee01";
pub(crate) const N2: &str = "00112233445566778899aabbccddee02";
pub(crate) const N3: &str = "00112233445566778899aabbccddee03";
pub(crate) const N4: &str = "00112233445566778899aabbccddee04";
pub(crate) const N5: &str = "00112233445566778899aabbccddee05";

pub(crate) fn linked(dir: &std::path::Path) -> Arc<Mutex<WebApp>> {
    let app = Arc::try_unwrap(build(dir))
        .expect("unique")
        .into_inner()
        .expect("inner");
    let links = LinkStore::open(dir).expect("links");
    Arc::new(Mutex::new(app.with_handoff([5u8; 32], links)))
}

pub(crate) fn sign(key: u8, kind: Kind, uid: &str, nonce: &str, exp: u64) -> String {
    Handoff::new([key; 32])
        .sign(kind, uid, "Nunzio", nonce, exp)
        .expect("sign")
}

pub(crate) fn post_to(
    app: &Arc<Mutex<WebApp>>,
    path: &str,
    origin: Option<&str>,
    body: &str,
) -> (u16, String) {
    let origin = origin.map_or_else(String::new, |o| format!("Origin: {o}\r\n"));
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: 192.168.86.142:8081\r\n{origin}Content-Length: {}\r\n\r\n",
        body.len()
    );
    let reply = app
        .lock()
        .expect("lock")
        .handle("10.0.0.7", head.as_bytes(), body.as_bytes());
    (
        reply.status,
        String::from_utf8_lossy(&reply.render()).into_owned(),
    )
}

pub(crate) fn grant(app: &Arc<Mutex<WebApp>>, uid: &str, nonce: &str) -> u16 {
    post_to(
        app,
        "/link/command",
        None,
        &sign(5, Kind::Grant, uid, nonce, 61_000),
    )
    .0
}
