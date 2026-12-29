use solar_sync::{DeviceId, DeviceRegistry};

use super::*;

fn dev(s: &str) -> DeviceId {
    DeviceId::parse(s).expect("id")
}

fn sid(s: &str) -> StepId {
    StepId(s.to_owned())
}

fn step(id: &str, deps: &[&str], exec: &str, budget: u64) -> Step {
    Step {
        id: sid(id),
        deps: deps.iter().map(|d| sid(d)).collect(),
        executor: exec.to_owned(),
        budget,
    }
}

#[test]
fn dispatch_picks_trusted_online_least_loaded() {
    let mut reg = DeviceRegistry::new();
    for d in ["pc-gpu", "pc-cad", "pc-nuovo"] {
        reg.enroll(dev(d)).expect("e");
    }
    reg.approve(&dev("pc-gpu")).expect("a");
    reg.approve(&dev("pc-cad")).expect("a");
    let mut d = Dispatcher::new();
    for (id, tag, online, load) in [
        ("pc-gpu", "autocad", true, 50),
        ("pc-cad", "autocad", true, 10),
        ("pc-nuovo", "autocad", true, 0),
    ] {
        d.register(Target {
            device: dev(id),
            tags: vec![tag.to_owned()],
            online,
            load,
        })
        .expect("r");
    }
    assert_eq!(d.pick("autocad", &reg).expect("p").as_str(), "pc-cad");
    assert!(d.pick("blender", &reg).is_err());
    d.register(Target {
        device: dev("pc-cad"),
        tags: vec!["autocad".to_owned()],
        online: false,
        load: 0,
    })
    .expect("r");
    assert_eq!(d.pick("autocad", &reg).expect("p").as_str(), "pc-gpu");
}

#[test]
fn workflow_validation() {
    assert!(Workflow::new(vec![]).is_err());
    assert!(Workflow::new(vec![step("a", &["a"], "x", 1)]).is_err());
    assert!(Workflow::new(vec![step("a", &["b"], "x", 1), step("b", &["a"], "x", 1)]).is_err());
    assert!(Workflow::new(vec![step("a", &[], "x", 1), step("a", &[], "x", 1)]).is_err());
    assert!(Workflow::new(vec![step("a", &["zz"], "x", 1)]).is_err());
    let w = Workflow::new(vec![step("b", &["a"], "dev", 5), step("a", &[], "dev", 5)]).expect("w");
    let order: Vec<&str> = w.order().expect("o").iter().map(|s| s.0.as_str()).collect();
    assert_eq!(order, ["a", "b"]);
}

#[test]
fn independent_verification_and_budget_enforced() {
    let w = Workflow::new(vec![step("a", &[], "dev", 5), step("b", &["a"], "dev", 5)]).expect("w");
    let mut run = WorkflowRun::new(&w);
    assert!(run.complete(&sid("b"), "qa", 1).is_err());
    assert!(run.complete(&sid("a"), "dev", 1).is_err());
    assert!(run.complete(&sid("a"), "qa", 9).is_err());
    run.complete(&sid("a"), "qa", 2).expect("c");
    assert!(run.complete(&sid("a"), "qa", 2).is_err());
    assert!(!run.finished());
    run.complete(&sid("b"), "qa", 3).expect("c");
    assert!(run.finished());
    assert_eq!(run.spent(), 5);
}

#[test]
fn safe_edit_cannot_skip_preview_or_confirm() {
    let mut e = SafeEdit::new(BridgeKind::Cad);
    assert!(e.advance(EditStage::Applied).is_err());
    e.advance(EditStage::WorkingCopy).expect("a");
    assert!(e.advance(EditStage::Confirmed).is_err());
    e.advance(EditStage::Previewed).expect("a");
    e.advance(EditStage::Confirmed).expect("a");
    e.advance(EditStage::Applied).expect("a");
    e.advance(EditStage::Idle).expect("reset");
    assert_eq!(e.stage(), EditStage::Idle);
    assert_eq!(e.kind(), BridgeKind::Cad);
}
