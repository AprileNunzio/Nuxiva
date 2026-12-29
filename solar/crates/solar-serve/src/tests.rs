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
