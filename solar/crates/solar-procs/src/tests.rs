use std::collections::BTreeSet;

use super::*;

fn svc(id: &str, start: StartKind, deps: &[&str], critical: bool) -> ServiceDef {
    ServiceDef {
        id: id.to_owned(),
        start,
        depends_on: deps.iter().map(|d| (*d).to_owned()).collect(),
        critical,
    }
}

fn graph() -> Graph {
    Graph::new(vec![
        svc("gateway", StartKind::Auto, &["identity"], true),
        svc("identity", StartKind::Auto, &[], true),
        svc("solar", StartKind::Auto, &["gateway"], false),
        svc("voice", StartKind::Manual, &["gateway"], false),
        svc("legacy", StartKind::Disabled, &[], false),
    ])
    .expect("graph")
}

#[test]
fn start_order_respects_dependencies_and_skips_manual() {
    let order = graph().start_order().expect("order");
    assert_eq!(order, vec!["identity", "gateway", "solar"]);
}

#[test]
fn rejects_cycles_unknown_and_duplicates() {
    assert!(
        Graph::new(vec![
            svc("a", StartKind::Auto, &["b"], false),
            svc("b", StartKind::Auto, &["a"], false),
        ])
        .is_err()
    );
    assert!(Graph::new(vec![svc("a", StartKind::Auto, &["x"], false)]).is_err());
    assert!(
        Graph::new(vec![
            svc("a", StartKind::Auto, &[], false),
            svc("a", StartKind::Auto, &[], false),
        ])
        .is_err()
    );
    assert!(Graph::new(vec![svc("a", StartKind::Auto, &["a"], false)]).is_err());
    assert!(Graph::new(vec![svc("A b", StartKind::Auto, &[], false)]).is_err());
}

#[test]
fn auto_service_cannot_need_disabled_one() {
    let g = Graph::new(vec![
        svc("a", StartKind::Auto, &["b"], false),
        svc("b", StartKind::Disabled, &[], false),
    ])
    .expect("graph");
    assert!(g.start_order().is_err());
}

#[test]
fn stop_is_guarded() {
    let g = graph();
    let running: BTreeSet<String> = ["identity", "gateway", "solar"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    assert!(g.can_stop("gateway", &running).is_err());
    assert!(g.can_stop("solar", &running).is_ok());
    assert!(g.can_stop("voice", &running).is_ok());
    assert!(g.can_stop("zzz", &running).is_err());
    let only_gateway: BTreeSet<String> = ["gateway".to_owned()].into();
    assert!(g.can_stop("identity", &only_gateway).is_err());
    assert_eq!(g.dependents("identity").len(), 3);
}

#[test]
fn restart_backs_off_and_gives_up() {
    let mut r = Restart::new(4, 1000, 5000);
    assert_eq!(r.on_failure(), Some(1000));
    assert_eq!(r.on_failure(), Some(2000));
    assert_eq!(r.on_failure(), Some(4000));
    assert_eq!(r.on_failure(), Some(5000));
    assert!(r.gave_up());
    assert_eq!(r.on_failure(), None);
    r.on_healthy();
    assert!(!r.gave_up());
    let mut huge = Restart::new(100, u64::MAX, 9);
    assert_eq!(huge.on_failure(), Some(9));
    assert_eq!(huge.on_failure(), Some(9));
}
