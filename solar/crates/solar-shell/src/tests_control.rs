use std::sync::Arc;

use solar_domain::testing::{CounterEntropy, FixedClock};
use solar_vault::StaticKeySource;

use crate::*;

#[test]
fn control_panels_read_consents_jobs_and_audit() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut controller = open_controller(
        dir.path(),
        &StaticKeySource::new([9; 32]),
        Arc::new(FixedClock::new(5_000)),
        Arc::new(CounterEntropy::default()),
    )
    .expect("controller");
    assert!(controller.consents().expect("consents").is_empty());
    assert!(controller.jobs().expect("jobs").is_empty());
    assert!(controller.audit().expect("audit").verified);
    assert!(controller.cancel_job("zz").is_err());
    assert!(controller.answer_consent(99, ConsentChoice::Deny).is_err());
}

#[test]
fn model_reply_is_stored_and_unsupported_tool_calls_fail() {
    use solar_agents::{Decision, FakeModel, ToolCall};
    let dir = tempfile::tempdir().expect("tmp");
    let model = Arc::new(FakeModel::new(vec![
        Decision::Final("risposta".into()),
        Decision::Call(ToolCall {
            name: "fs.read".into(),
            args: serde_json::json!({}),
        }),
    ]));
    let mut controller = open_controller(
        dir.path(),
        &StaticKeySource::new([9; 32]),
        Arc::new(FixedClock::new(5_000)),
        Arc::new(CounterEntropy::default()),
    )
    .expect("controller")
    .with_model(model);
    let project = controller.create_project("Casa").expect("create");
    controller.send(&project.id, "ciao").expect("send");
    let line = controller.reply(&project.id).expect("reply").expect("some");
    assert!(!line.mine);
    assert_eq!(controller.history(&project.id).expect("h").len(), 2);
    controller.send(&project.id, "ancora").expect("send");
    assert!(controller.reply(&project.id).is_err());
}
