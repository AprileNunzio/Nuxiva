use crate::*;

fn node(id: &str, latency: u32, auth: bool) -> Node {
    Node {
        id: id.to_owned(),
        authenticated: auth,
        accepts_masked_only: true,
        latency_ms: latency,
        breaker: Breaker::new(3, 10_000),
    }
}

#[test]
fn picks_fastest_authenticated_node() {
    let nodes = [
        node("b", 40, true),
        node("a", 20, true),
        node("c", 5, false),
    ];
    assert_eq!(
        select(&nodes, true, 100, true, 0),
        Target::Remote("a".to_owned())
    );
}

#[test]
fn never_sends_unmasked_frames() {
    let nodes = [node("a", 20, true)];
    assert_eq!(select(&nodes, false, 100, true, 0), Target::Local);
    assert_eq!(select(&nodes, false, 100, false, 0), Target::None);
}

#[test]
fn slow_node_falls_back_to_local() {
    assert_eq!(
        select(&[node("a", 500, true)], true, 100, true, 0),
        Target::Local
    );
}

#[test]
fn breaker_opens_and_recovers() {
    let mut b = Breaker::new(2, 1_000);
    b.failure(0);
    assert!(b.available(0));
    b.failure(10);
    assert!(!b.available(500));
    assert!(b.available(1_100));
    b.success();
    assert!(b.available(0));
    let mut n = node("a", 10, true);
    n.breaker.failure(0);
    n.breaker.failure(0);
    n.breaker.failure(0);
    assert_eq!(select(&[n], true, 100, true, 100), Target::Local);
}
