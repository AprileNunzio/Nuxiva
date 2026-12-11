use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use tokio::net::UdpSocket;

use crate::blocklist::{Category, Filter, Verdict, parse_list, valid_domain};
use crate::cache::{Cache, Key};
use crate::config::{Config, Runtime};
use crate::limiter::Limiter;
use crate::net::{Cidr, is_private};
use crate::reply::{self, BlockMode, NXDOMAIN, REFUSED, SERVFAIL};
use crate::resolver::{Engine, Transport};
use crate::stats::{Outcome, Stats};
use crate::wire::{
    Malformed, TYPE_A, TYPE_AAAA, TYPE_ANY, TYPE_CNAME, parse_query, read_name, records, u16_at,
};

fn name_bytes(name: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for label in name.split('.') {
        out.push(u8::try_from(label.len()).unwrap_or(0));
        out.extend_from_slice(label.as_bytes());
    }
    out.push(0);
    out
}

fn query(id: u16, name: &str, qtype: u16, edns: Option<u16>) -> Vec<u8> {
    let mut out = id.to_be_bytes().to_vec();
    out.extend_from_slice(&[0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, u8::from(edns.is_some())]);
    out.extend_from_slice(&name_bytes(name));
    out.extend_from_slice(&qtype.to_be_bytes());
    out.extend_from_slice(&1u16.to_be_bytes());
    if let Some(size) = edns {
        out.push(0);
        out.extend_from_slice(&41u16.to_be_bytes());
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
    }
    out
}

fn answer(rtype: u16, ttl: u32, data: &[u8]) -> Vec<u8> {
    let mut out = vec![0xC0, 0x0C];
    out.extend_from_slice(&rtype.to_be_bytes());
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&ttl.to_be_bytes());
    out.extend_from_slice(&u16::try_from(data.len()).unwrap_or(0).to_be_bytes());
    out.extend_from_slice(data);
    out
}

fn respond(request: &[u8], record: Option<Vec<u8>>) -> Vec<u8> {
    let Ok(parsed) = parse_query(request) else {
        return Vec::new();
    };
    let mut out = request
        .get(..parsed.question_end)
        .map(<[u8]>::to_vec)
        .unwrap_or_default();
    if let Some(flags) = out.get_mut(2..4) {
        flags.copy_from_slice(&[0x81, 0x80]);
    }
    if let Some(count) = out.get_mut(6..8) {
        count.copy_from_slice(&u16::from(record.is_some()).to_be_bytes());
    }
    if let Some(extra) = out.get_mut(10..12) {
        extra.copy_from_slice(&[0, 0]);
    }
    if let Some(record) = record {
        out.extend_from_slice(&record);
    }
    out
}

async fn fake_upstream(hits: Arc<AtomicUsize>) -> SocketAddr {
    let socket = UdpSocket::bind("127.0.0.1:0").await.map_err(|_| ()).ok();
    let socket = socket.unwrap_or_else(|| std::process::abort());
    let address = socket
        .local_addr()
        .unwrap_or_else(|_| std::process::abort());
    tokio::spawn(async move {
        let mut buffer = vec![0u8; 2048];
        while let Ok((size, peer)) = socket.recv_from(&mut buffer).await {
            hits.fetch_add(1, Ordering::SeqCst);
            let request = buffer.get(..size).map(<[u8]>::to_vec).unwrap_or_default();
            let name = parse_query(&request).map(|q| q.name).unwrap_or_default();
            let record = if name.starts_with("cloak.") {
                Some(answer(TYPE_CNAME, 300, &name_bytes("pixel.adnet.test")))
            } else if name.starts_with("rebind.") {
                Some(answer(TYPE_A, 300, &[192, 168, 1, 10]))
            } else if name.starts_with("big.") {
                Some(answer(16, 300, &vec![b'x'; 900]))
            } else {
                Some(answer(TYPE_A, 120, &[93, 184, 216, 34]))
            };
            let _ = socket.send_to(&respond(&request, record), peer).await;
        }
    });
    address
}

fn config_for(upstream: SocketAddr) -> Config {
    Config {
        upstreams: vec![upstream.to_string()],
        deny: vec!["ads.example.com".to_owned(), "adnet.test".to_owned()],
        allow: vec!["safe.ads.example.com".to_owned()],
        state_dir: std::env::temp_dir()
            .join("nuxiva-dns-test")
            .display()
            .to_string(),
        ..Config::default()
    }
}

async fn engine() -> (Engine, Arc<AtomicUsize>) {
    let hits = Arc::new(AtomicUsize::new(0));
    let upstream = fake_upstream(hits.clone()).await;
    (Engine::new(Runtime::build(config_for(upstream))), hits)
}

const LAN: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 50));

#[test]
fn names_follow_compression_and_reject_loops() {
    let mut packet = vec![0u8; 12];
    packet.extend_from_slice(&name_bytes("www.Example.com"));
    let pointer_at = packet.len();
    packet.extend_from_slice(&[3, b'm', b'a', b'i', 0xC0, 16]);
    assert_eq!(
        read_name(&packet, 12).map(|n| n.0),
        Some("www.example.com".to_owned())
    );
    assert_eq!(
        read_name(&packet, pointer_at).map(|n| n.0),
        Some("mai.example.com".to_owned())
    );
    let looped = [0xC0, 0x00];
    assert_eq!(read_name(&looped, 0), None);
    assert_eq!(read_name(&[0x80, 0], 0), None);
    assert_eq!(read_name(&[3, b'a', b' ', b'b', 0], 0), None);
    assert_eq!(read_name(&[5, b'a'], 0), None);
}

#[test]
fn queries_are_validated() {
    let ok = parse_query(&query(7, "Example.COM", TYPE_A, Some(1400)));
    assert_eq!(ok.as_ref().map(|q| q.name.as_str()), Ok("example.com"));
    assert_eq!(ok.as_ref().map(|q| q.edns), Ok(Some(1400)));
    assert_eq!(parse_query(&[0, 1, 2]), Err(Malformed::Short));
    let mut response = query(1, "a.com", TYPE_A, None);
    response[2] |= 0x80;
    assert_eq!(parse_query(&response), Err(Malformed::NotQuery));
    let mut opcode = query(1, "a.com", TYPE_A, None);
    opcode[2] |= 0x28;
    assert_eq!(parse_query(&opcode), Err(Malformed::Opcode));
    let mut two = query(1, "a.com", TYPE_A, None);
    two[5] = 2;
    assert_eq!(parse_query(&two), Err(Malformed::Count));
}

#[test]
fn lists_in_every_common_format_are_read() {
    let text = "# note\n0.0.0.0 ads.one.com\n127.0.0.1 localhost\n||two.net^\n||path.net/x^\n@@||ok.net^\n! c\nthree.org # tail\n[Adblock]\n||wild*.com^\nbad_domain\nAds.Four.io.\n";
    let domains = parse_list(text);
    assert_eq!(
        domains,
        vec!["ads.one.com", "two.net", "three.org", "ads.four.io"]
    );
    assert!(valid_domain("a-b.example.com"));
    assert!(!valid_domain("-a.com") && !valid_domain("com") && !valid_domain("a..com"));
}

#[test]
fn filter_matches_subdomains_and_allow_wins() {
    let mut filter = Filter::default();
    filter.block_all(
        Category::Ads,
        vec!["ads.example.com".to_owned(), "net".to_owned()],
    );
    filter.block_all(Category::Malware, vec!["evil.org".to_owned()]);
    filter.allow_all(vec!["safe.ads.example.com".to_owned()]);
    assert_eq!(
        filter.check("ads.example.com"),
        Verdict::Block(Category::Ads)
    );
    assert_eq!(
        filter.check("x.y.ads.example.com"),
        Verdict::Block(Category::Ads)
    );
    assert_eq!(filter.check("example.com"), Verdict::Allow);
    assert_eq!(filter.check("notads.example.com"), Verdict::Allow);
    assert_eq!(filter.check("a.safe.ads.example.com"), Verdict::Allow);
    assert_eq!(filter.check("evil.org"), Verdict::Block(Category::Malware));
    assert_eq!(filter.check("anything.net"), Verdict::Allow);
}

#[test]
fn networks_cover_both_families() {
    let lan = Cidr::parse("192.168.0.0/16");
    assert_eq!(lan.map(|c| c.contains(LAN)), Some(true));
    assert_eq!(
        lan.map(|c| c.contains("192.169.0.1".parse().unwrap_or(LAN))),
        Some(false)
    );
    assert_eq!(
        Cidr::parse("0.0.0.0/0").map(|c| c.contains(LAN)),
        Some(true)
    );
    assert_eq!(Cidr::parse("10.0.0.1/33"), None);
    assert!(is_private("fd12::1".parse().unwrap_or(LAN)));
    assert!(is_private("::ffff:10.1.1.1".parse().unwrap_or(LAN)));
    assert!(!is_private("2001:db8::1".parse().unwrap_or(LAN)));
    assert!(!is_private("8.8.8.8".parse().unwrap_or(LAN)));
}

#[test]
fn replies_are_well_formed() {
    let packet = query(0x1234, "ads.example.com", TYPE_A, None);
    let parsed = parse_query(&packet).unwrap_or_else(|_| std::process::abort());
    let nx = reply::blocked(&packet, &parsed, BlockMode::Nxdomain);
    assert_eq!(u16_at(&nx, 0), Some(0x1234));
    assert_eq!(reply::rcode_of(&nx), Some(NXDOMAIN));
    assert_eq!(
        reply::rcode_of(&reply::blocked(&packet, &parsed, BlockMode::Refused)),
        Some(REFUSED)
    );
    let hole = reply::blocked(&packet, &parsed, BlockMode::Sinkhole);
    let found = records(&hole, parsed.question_end).unwrap_or_default();
    assert_eq!(found.len(), 1);
    assert_eq!(hole.get(hole.len() - 4..), Some(&[0u8, 0, 0, 0][..]));
    let aaaa = query(1, "ads.example.com", 15, None);
    let mx = parse_query(&aaaa).unwrap_or_else(|_| std::process::abort());
    let empty = reply::blocked(&aaaa, &mx, BlockMode::Sinkhole);
    assert_eq!(records(&empty, mx.question_end).map(|r| r.len()), Some(0));
    assert_eq!(reply::limit_for(&parsed), 512);
    let big = parse_query(&query(1, "a.com", TYPE_AAAA, Some(4096)))
        .unwrap_or_else(|_| std::process::abort());
    assert_eq!(reply::limit_for(&big), 1232);
}

#[test]
fn cache_rewrites_ttl_and_expires() {
    let cache = Cache::new(16);
    let key = Key {
        name: "a.com".into(),
        qtype: 1,
        qclass: 1,
        edns: false,
    };
    let packet = query(1, "a.com", TYPE_A, None);
    let mut response = respond(&packet, Some(answer(TYPE_A, 300, &[1, 2, 3, 4])));
    let ttl_at = response.len() - 10;
    response[ttl_at..ttl_at + 4].copy_from_slice(&300u32.to_be_bytes());
    let start = Instant::now();
    cache.put(key.clone(), response, vec![ttl_at], 300, start);
    let hit = cache
        .get(&key, start + Duration::from_secs(100))
        .unwrap_or_default();
    assert_eq!(crate::wire::u32_at(&hit, ttl_at), Some(200));
    assert!(cache.get(&key, start + Duration::from_secs(301)).is_none());
    assert!(cache.is_empty());
}

#[test]
fn limiter_refills_over_time() {
    let limiter = Limiter::new(2);
    let start = Instant::now();
    let allowed = (0..10).filter(|_| limiter.allow(LAN, start)).count();
    assert_eq!(allowed, 4);
    assert!(limiter.allow(LAN, start + Duration::from_secs(1)));
}

#[test]
fn stats_count_and_rank_blocked_names() {
    let stats = Stats::default();
    for _ in 0..3 {
        stats.record(LAN, "ads.example.com", 1, Outcome::Blocked("ads"), true);
    }
    stats.record(LAN, "ok.com", 1, Outcome::Forwarded, true);
    stats.record(LAN, "secret.com", 1, Outcome::Blocked("ads"), false);
    let snap = stats.snapshot(10, 2);
    assert_eq!(snap["total"], 5);
    assert_eq!(snap["blocked"], 4);
    assert_eq!(snap["top_blocked"][0]["name"], "ads.example.com");
    assert_eq!(snap["recent"].as_array().map(Vec::len), Some(4));
}

async fn ask(engine: &Engine, name: &str, qtype: u16) -> Option<Vec<u8>> {
    engine
        .handle(LAN, &query(9, name, qtype, None), Transport::Udp)
        .await
}

#[tokio::test]
async fn allowed_names_are_forwarded_then_served_from_cache() {
    let (engine, hits) = engine().await;
    let first = ask(&engine, "example.com", TYPE_A)
        .await
        .unwrap_or_default();
    assert_eq!(reply::rcode_of(&first), Some(0));
    assert_eq!(u16_at(&first, 0), Some(9));
    let second = engine
        .handle(LAN, &query(77, "example.com", TYPE_A, None), Transport::Udp)
        .await
        .unwrap_or_default();
    assert_eq!(u16_at(&second, 0), Some(77));
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    assert_eq!(engine.stats.snapshot(0, 0)["cached"], 1);
}

#[tokio::test]
async fn blocked_names_never_reach_the_upstream() {
    let (engine, hits) = engine().await;
    let response = ask(&engine, "tracker.ads.example.com", TYPE_A)
        .await
        .unwrap_or_default();
    assert_eq!(reply::rcode_of(&response), Some(NXDOMAIN));
    let allowed = ask(&engine, "safe.ads.example.com", TYPE_A)
        .await
        .unwrap_or_default();
    assert_eq!(reply::rcode_of(&allowed), Some(0));
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn cname_cloaking_is_blocked_and_not_cached() {
    let (engine, hits) = engine().await;
    let response = ask(&engine, "cloak.shop.com", TYPE_A)
        .await
        .unwrap_or_default();
    assert_eq!(reply::rcode_of(&response), Some(NXDOMAIN));
    let again = ask(&engine, "cloak.shop.com", TYPE_A)
        .await
        .unwrap_or_default();
    assert_eq!(reply::rcode_of(&again), Some(NXDOMAIN));
    assert_eq!(hits.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn dns_rebinding_to_private_addresses_is_refused() {
    let (engine, _) = engine().await;
    let response = ask(&engine, "rebind.attacker.com", TYPE_A)
        .await
        .unwrap_or_default();
    assert_eq!(reply::rcode_of(&response), Some(NXDOMAIN));
    assert_eq!(engine.stats.snapshot(0, 0)["rebinding"], 1);
    let local = ask(&engine, "rebind.printer.lan", TYPE_A)
        .await
        .unwrap_or_default();
    assert_eq!(reply::rcode_of(&local), Some(0));
}

#[tokio::test]
async fn outsiders_and_abusive_queries_are_not_served() {
    let (engine, hits) = engine().await;
    let outsider = IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8));
    assert!(
        engine
            .handle(
                outsider,
                &query(1, "example.com", TYPE_A, None),
                Transport::Udp
            )
            .await
            .is_none()
    );
    let any = ask(&engine, "example.com", TYPE_ANY)
        .await
        .unwrap_or_default();
    assert_eq!(reply::rcode_of(&any), Some(REFUSED));
    assert!(
        engine
            .handle(LAN, &[1, 2, 3], Transport::Udp)
            .await
            .is_none()
    );
    let mut junk = query(5, "a.com", TYPE_A, None);
    junk[5] = 9;
    let formerr = engine
        .handle(LAN, &junk, Transport::Udp)
        .await
        .unwrap_or_default();
    assert_eq!(reply::rcode_of(&formerr), Some(1));
    assert_eq!(hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn oversized_udp_answers_are_truncated_but_not_over_tcp() {
    let (engine, _) = engine().await;
    let udp = ask(&engine, "big.example.com", 16)
        .await
        .unwrap_or_default();
    assert!(udp.len() < 100);
    assert_eq!(u16_at(&udp, 2).map(|f| f & 0x0200), Some(0x0200));
    let tcp = engine
        .handle(LAN, &query(3, "big.example.com", 16, None), Transport::Tcp)
        .await
        .unwrap_or_default();
    assert!(tcp.len() > 900);
}

#[tokio::test]
async fn dead_upstream_yields_servfail() {
    let socket = UdpSocket::bind("127.0.0.1:0").await.map_err(|_| ()).ok();
    let address = socket
        .and_then(|s| s.local_addr().ok())
        .unwrap_or_else(|| std::process::abort());
    let engine = Engine::new(Runtime::build(config_for(address)));
    let response = ask(&engine, "example.com", TYPE_A)
        .await
        .unwrap_or_default();
    assert_eq!(reply::rcode_of(&response), Some(SERVFAIL));
}

#[tokio::test]
async fn disabled_filter_forwards_everything() {
    let hits = Arc::new(AtomicUsize::new(0));
    let upstream = fake_upstream(hits.clone()).await;
    let engine = Engine::new(Runtime::build(Config {
        enabled: false,
        ..config_for(upstream)
    }));
    let response = ask(&engine, "tracker.ads.example.com", TYPE_A)
        .await
        .unwrap_or_default();
    assert_eq!(reply::rcode_of(&response), Some(0));
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}
