use crate::tests::spec;
use crate::*;

fn parent_queue() -> Queue {
    let mut q = Queue::new(Settings::default());
    let mut p = spec("p", Class::Background, 1);
    p.scope = vec!["mail".into(), "calendar".into()];
    p.risk_max = Risk::Medium;
    p.budget.tokens = 1_000;
    q.submit(p, 0).expect("parent");
    q
}

fn child() -> TaskSpec {
    let mut c = spec("c", Class::Background, 1);
    c.parent = Some("p".into());
    c.scope = vec!["mail".into()];
    c.risk_max = Risk::Low;
    c.budget.tokens = 500;
    c
}

#[test]
fn a_narrower_child_is_accepted() {
    let mut q = parent_queue();
    assert_eq!(q.submit(child(), 0), Ok(Submitted::Accepted));
}

#[test]
fn a_child_cannot_widen_scope() {
    let mut q = parent_queue();
    let mut c = child();
    c.scope.push("files".into());
    assert_eq!(q.submit(c, 0), Err(TaskqError::Widened));
}

#[test]
fn a_child_cannot_raise_risk() {
    let mut q = parent_queue();
    let mut c = child();
    c.risk_max = Risk::High;
    assert_eq!(q.submit(c, 0), Err(TaskqError::Widened));
}

#[test]
fn a_child_cannot_raise_budget() {
    let mut q = parent_queue();
    let mut c = child();
    c.budget.tokens = 1_001;
    assert_eq!(q.submit(c, 0), Err(TaskqError::Widened));
    let mut c = child();
    c.budget.wall_ms = 1_001;
    assert_eq!(q.submit(c, 0), Err(TaskqError::Widened));
}

#[test]
fn widened_code_roundtrips() {
    assert_eq!(
        TaskqError::from_code(TaskqError::Widened.code()),
        Some(TaskqError::Widened)
    );
}
