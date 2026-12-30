use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

use crate::config::Config;
use crate::{build, listen, tls};

fn scratch(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    std::env::temp_dir().join(format!("solar-serve-{tag}-{}-{nanos}", std::process::id()))
}

fn config(dir: PathBuf) -> Config {
    Config {
        bind: "127.0.0.1:0".parse().expect("addr"),
        rp_id: "localhost".to_owned(),
        origin: "https://localhost:8181".to_owned(),
        state_dir: dir,
        tls_names: vec!["localhost".to_owned()],
        fresh_ms: 300_000,
        os_dir: None,
    }
}

#[test]
fn plain_http_is_never_answered() {
    let dir = scratch("tls");
    let config = config(dir.clone());
    let built = build(&config).expect("build");
    let shared = built.shared;
    let tls = tls::server_config(built.certs).expect("tls");
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let server = std::thread::spawn(move || listen::serve_connections(&listener, &shared, &tls, 1));
    let mut client = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    client
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("timeout");
    client
        .write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .expect("write");
    let mut reply = Vec::new();
    let _ = client.read_to_end(&mut reply);
    let text = String::from_utf8_lossy(&reply);
    assert!(!text.contains("HTTP/1."), "{text}");
    assert!(!text.contains("\"status\""), "{text}");
    drop(client);
    server.join().expect("join");
    assert!(std::fs::remove_dir_all(dir).is_ok());
}

#[test]
fn tls_material_is_created_once_and_reused() {
    let dir = scratch("reuse");
    std::fs::create_dir_all(&dir).expect("dir");
    let names = vec!["localhost".to_owned(), "127.0.0.1".to_owned()];
    let first = tls::CertStore::open(&dir, &names, 1_000_000)
        .expect("first")
        .leaf_der();
    let second = tls::CertStore::open(&dir, &names, 2_000_000)
        .expect("second")
        .leaf_der();
    assert_eq!(first, second);
    assert!(std::fs::remove_dir_all(dir).is_ok());
}

#[test]
fn rotation_swaps_the_certificate_and_tracks_expiry() {
    let dir = scratch("rotate");
    std::fs::create_dir_all(&dir).expect("dir");
    let names = vec!["localhost".to_owned()];
    let now = 1_800_000_000_000_u64;
    let store = tls::CertStore::open(&dir, &names, now).expect("open");
    let before = store.leaf_der();
    let info = store.info(now);
    assert_eq!(info.generation, 0);
    assert!(info.days_left >= 89 && !info.expiring);
    let rotated = store.rotate(now + 1000).expect("rotate");
    assert_eq!(rotated.generation, 1);
    assert_ne!(before, store.leaf_der());
    let late = store.info(now + 70 * 86_400_000);
    assert!(late.expiring);
    let reopened = tls::CertStore::open(&dir, &names, now + 2000).expect("reopen");
    assert_eq!(reopened.leaf_der(), store.leaf_der());
    let expired = tls::CertStore::open(&dir, &names, now + 200 * 86_400_000).expect("expired");
    assert_ne!(expired.leaf_der(), store.leaf_der());
    assert!(std::fs::remove_dir_all(dir).is_ok());
}

#[test]
fn os_mode_serves_the_shell_and_guards_v1() {
    use solar_console::Handler;
    let dir = scratch("osmode");
    let web = dir.join("web");
    std::fs::create_dir_all(web.join("assets")).expect("dirs");
    std::fs::write(web.join("index.html"), b"<html>shell</html>").expect("index");
    std::fs::write(web.join("assets/a-1.js"), b"1").expect("asset");
    let mut config = config(dir.clone());
    config.os_dir = Some(web);
    let built = build(&config).expect("build");
    let mut console = built.shared.0.lock().expect("lock");
    let shell = String::from_utf8(console.handle("p", 1, b"GET / HTTP/1.1\r\nHost: x\r\n\r\n"))
        .expect("utf8");
    assert!(shell.contains("shell"));
    assert!(shell.contains("Strict-Transport-Security"));
    let asset = String::from_utf8(console.handle(
        "p",
        2,
        b"GET /assets/a-1.js HTTP/1.1\r\nHost: x\r\n\r\n",
    ))
    .expect("utf8");
    assert!(asset.contains("immutable"));
    let widgets =
        String::from_utf8(console.handle("p", 3, b"GET /widgets HTTP/1.1\r\nHost: x\r\n\r\n"))
            .expect("utf8");
    assert!(widgets.contains("text/html"));
    assert!(!widgets.contains("shell"));
    let api = String::from_utf8(console.handle(
        "p",
        4,
        b"GET /api/v1/session HTTP/1.1\r\nHost: x\r\n\r\n",
    ))
    .expect("utf8");
    assert!(api.starts_with("HTTP/1.1 401"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn v1_is_absent_without_os_mode() {
    use solar_console::Handler;
    let dir = scratch("noos");
    let built = build(&config(dir.clone())).expect("build");
    let mut console = built.shared.0.lock().expect("lock");
    let reply = String::from_utf8(console.handle(
        "p",
        1,
        b"GET /api/v1/session HTTP/1.1\r\nHost: x\r\n\r\n",
    ))
    .expect("utf8");
    assert!(!reply.contains("200 OK"));
    let _ = std::fs::remove_dir_all(dir);
}
