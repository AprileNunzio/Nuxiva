use std::net::IpAddr;

use nuxiva_cam_proto::{AccessRequest, CamError};

use crate::cidr::Cidr;
use crate::guard::Guard;
use crate::io::read_limited;
use crate::redact::redact;

fn request(networks: &[&str], own: &[&str]) -> AccessRequest {
    AccessRequest {
        host: "10.0.0.5".to_owned(),
        port: 0,
        user: String::new(),
        password: String::new(),
        networks: networks.iter().map(|s| (*s).to_owned()).collect(),
        own_addrs: own.iter().map(|s| (*s).to_owned()).collect(),
        allow_basic_plain: false,
        brand_hint: String::new(),
    }
}

fn ip(text: &str) -> IpAddr {
    text.parse().unwrap_or(IpAddr::from([0, 0, 0, 0]))
}

#[test]
fn private_ranges_are_allowed_by_default() {
    let guard = Guard::from_request(&request(&[], &[])).unwrap_or_else(|_| unreachable!());
    for ok in [
        "10.1.2.3",
        "172.16.0.9",
        "172.31.255.1",
        "192.168.1.20",
        "fd00::5",
    ] {
        assert!(guard.check_ip(ip(ok)).is_ok(), "{ok}");
    }
}

#[test]
fn hostile_targets_are_denied() {
    let guard =
        Guard::from_request(&request(&[], &["192.168.1.2"])).unwrap_or_else(|_| unreachable!());
    for bad in [
        "127.0.0.1",
        "169.254.169.254",
        "0.0.0.0",
        "224.0.0.1",
        "255.255.255.255",
        "8.8.8.8",
        "172.32.0.1",
        "192.168.1.2",
        "::1",
        "fe80::1",
        "::ffff:127.0.0.1",
        "2001:db8::1",
    ] {
        assert_eq!(guard.check_ip(ip(bad)), Err(CamError::NetDenied), "{bad}");
    }
}

#[test]
fn explicit_networks_restrict_further() {
    let guard =
        Guard::from_request(&request(&["192.168.5.0/24"], &[])).unwrap_or_else(|_| unreachable!());
    assert!(guard.check_ip(ip("192.168.5.40")).is_ok());
    assert_eq!(guard.check_ip(ip("192.168.6.40")), Err(CamError::NetDenied));
    assert!(Guard::from_request(&request(&["nonsense"], &[])).is_err());
    assert!(Cidr::parse("10.0.0.0/33").is_err());
}

#[test]
fn literal_and_named_hosts_resolve_once() {
    let guard = Guard::from_request(&request(&[], &[])).unwrap_or_else(|_| unreachable!());
    let target = guard
        .resolve("192.168.1.9", 554)
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(target.addr().to_string(), "192.168.1.9:554");
    assert_eq!(guard.resolve("localhost", 554), Err(CamError::NetDenied));
    assert_eq!(guard.resolve("127.0.0.1", 80), Err(CamError::NetDenied));
}

#[test]
fn redirected_uri_must_match_resolved_host() {
    let guard = Guard::from_request(&request(&[], &[])).unwrap_or_else(|_| unreachable!());
    let expected = ip("192.168.1.9");
    assert!(guard.recheck_uri_host("192.168.1.9", expected).is_ok());
    assert!(guard.recheck_uri_host("192.168.1.10", expected).is_err());
    assert!(guard.recheck_uri_host("evil.example", expected).is_err());
}

#[test]
fn redaction_hides_credentials() {
    let text = "failed rtsp://admin:hunter2@192.168.1.5:554/live and retry";
    let out = redact(text, &["hunter2"]);
    assert!(!out.contains("hunter2"));
    assert!(!out.contains("admin:"));
    assert!(out.contains("rtsp://***@192.168.1.5:554/live"));
}

#[test]
fn reads_stop_at_the_limit() {
    let data = vec![7_u8; 10_000];
    let mut slice = data.as_slice();
    assert_eq!(
        read_limited(&mut slice, 20_000).map(|v| v.len()),
        Ok(10_000)
    );
    let mut slice = data.as_slice();
    assert_eq!(read_limited(&mut slice, 100), Err(CamError::TooLarge));
}
