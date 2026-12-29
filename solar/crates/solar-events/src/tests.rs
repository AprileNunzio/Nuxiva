use serde_json::json;
use solar_domain::SolarError;

use super::*;

fn event(topic: &str) -> Event {
    Event::new(Topic::parse(topic).expect("topic"), 1, 0, json!({"a": 1})).expect("evento")
}

#[test]
fn delivers_by_prefix_only() {
    let bus = EventBus::new();
    let jobs = bus.subscribe("solar.jobs").expect("sub");
    let all = bus.subscribe("solar").expect("sub");
    assert_eq!(bus.publish(&event("solar.jobs.done")).expect("pub"), 2);
    assert_eq!(bus.publish(&event("solar.memory.saved")).expect("pub"), 1);
    assert!(jobs.try_next().is_some());
    assert!(jobs.try_next().is_none());
    assert!(all.try_next().is_some());
    assert!(all.try_next().is_some());
}

#[test]
fn prefix_does_not_match_partial_segments() {
    let bus = EventBus::new();
    let sub = bus.subscribe("solar.job").expect("sub");
    assert_eq!(bus.publish(&event("solar.jobs.done")).expect("pub"), 0);
    assert!(sub.try_next().is_none());
}

#[test]
fn dropped_subscribers_are_pruned() {
    let bus = EventBus::new();
    drop(bus.subscribe("solar").expect("sub"));
    assert_eq!(bus.publish(&event("solar.x")).expect("pub"), 0);
}

#[test]
fn slow_subscriber_does_not_block_publisher() {
    let bus = EventBus::new();
    let _slow = bus.subscribe("solar").expect("sub");
    for _ in 0..1000 {
        bus.publish(&event("solar.tick")).expect("pub");
    }
}

#[test]
fn rejects_bad_topics_and_oversize_payload() {
    for topic in ["", "nodot", "A.b", "a..b", ".ab", "a.b."] {
        assert!(Topic::parse(topic).is_err());
    }
    let big = json!("x".repeat(MAX_PAYLOAD_BYTES));
    assert!(Event::new(Topic::parse("a.b").expect("t"), 1, 0, big).is_err());
    assert!(EventBus::new().subscribe("").is_err());
}

#[test]
fn global_handler_publishes_masked_error() {
    let bus = EventBus::new();
    let sub = bus.subscribe("solar.error").expect("sub");
    let handler = GlobalErrorHandler::new(bus);
    let error = SolarError::denied("solar.error.test").with_detail("segreto");
    let severity = handler.report("plugin", &error, 5).expect("report");
    assert_eq!(severity, Severity::Critical);
    let received = sub.try_next().expect("evento");
    assert_eq!(received.topic().as_str(), ERROR_TOPIC);
    assert!(!received.payload().to_string().contains("segreto"));
}
