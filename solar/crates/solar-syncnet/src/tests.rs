use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use solar_sync::{DeviceId, DeviceRegistry, Op, OpLog};

use super::*;

fn dev(name: &str) -> DeviceId {
    DeviceId::parse(name).expect("id")
}

fn registry(names: &[&str]) -> DeviceRegistry {
    let mut reg = DeviceRegistry::new();
    for name in names {
        reg.enroll(dev(name)).expect("enroll");
        reg.approve(&dev(name)).expect("approve");
    }
    reg
}

fn op(device: &str, seq: u64, at: u64, key: &str, value: &str) -> Op {
    Op {
        device: dev(device),
        seq,
        at_ms: at,
        key: key.to_owned(),
        value: Some(value.to_owned()),
    }
}

fn sync_pair(
    a: &mut OpLog,
    b: &mut OpLog,
    reg_a: &DeviceRegistry,
    reg_b: &DeviceRegistry,
) -> (usize, usize) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let mut server_log = b.clone();
    let reg = reg_b.clone();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("timeout");
        let applied = exchange_as_server(&mut stream, &mut server_log, &reg).expect("server");
        (applied, server_log)
    });
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("timeout");
    let from_server = exchange_as_client(&mut stream, a, reg_a).expect("client");
    let (from_client, updated) = server.join().expect("join");
    *b = updated;
    (from_server, from_client)
}

#[test]
fn offline_edits_converge_over_a_real_socket() {
    let reg = registry(&["pc-studio", "pc-camera"]);
    let mut a = OpLog::new();
    let mut b = OpLog::new();
    a.apply(op("pc-studio", 1, 10, "nota", "da studio"), &reg)
        .expect("a1");
    a.apply(op("pc-studio", 2, 30, "comune", "A"), &reg)
        .expect("a2");
    b.apply(op("pc-camera", 1, 20, "altra", "da camera"), &reg)
        .expect("b1");
    b.apply(op("pc-camera", 2, 40, "comune", "B"), &reg)
        .expect("b2");
    let (got_a, got_b) = sync_pair(&mut a, &mut b, &reg, &reg);
    assert_eq!((got_a, got_b), (2, 2));
    assert_eq!(a.vector(), b.vector());
    assert_eq!(a.get("comune"), Some("B"));
    assert_eq!(b.get("comune"), Some("B"));
    assert_eq!(a.get("altra"), Some("da camera"));
    assert_eq!(b.get("nota"), Some("da studio"));
    let (again_a, again_b) = sync_pair(&mut a, &mut b, &reg, &reg);
    assert_eq!((again_a, again_b), (0, 0));
}

#[test]
fn untrusted_devices_abort_the_session() {
    let trusted = registry(&["pc-studio"]);
    let both = registry(&["pc-studio", "intruso"]);
    let mut a = OpLog::new();
    let mut b = OpLog::new();
    b.apply(op("intruso", 1, 5, "k", "v"), &both).expect("b1");
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("timeout");
        let _ = exchange_as_server(&mut stream, &mut b, &both);
    });
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("timeout");
    assert!(exchange_as_client(&mut stream, &mut a, &trusted).is_err());
    assert!(a.get("k").is_none());
    drop(stream);
    server.join().expect("join");
}

#[test]
fn garbage_from_the_peer_is_rejected() {
    use std::io::Write;
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let peer = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        stream.write_all(&[0xde; 64]).expect("write");
    });
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("timeout");
    let mut log = OpLog::new();
    assert!(exchange_as_server(&mut stream, &mut log, &registry(&[])).is_err());
    peer.join().expect("join");
}

#[test]
fn large_logs_are_sent_in_batches() {
    let reg = registry(&["pc-studio", "pc-camera"]);
    let mut a = OpLog::new();
    for i in 1..=700u64 {
        a.apply(op("pc-studio", i, i, &format!("k{i}"), "v"), &reg)
            .expect("op");
    }
    let mut b = OpLog::new();
    let (got_a, got_b) = sync_pair(&mut a, &mut b, &reg, &reg);
    assert_eq!((got_a, got_b), (0, 700));
    assert_eq!(a.vector(), b.vector());
}
