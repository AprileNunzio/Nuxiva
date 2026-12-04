use std::collections::BTreeSet;

use capability_registry::Effect;
use reason_plan::Plan;
use reason_replan::{Attempt, Decision, Kind, Tracker};

use crate::engine::Engine;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Replan {
    Nothing,
    Again { exclude: Vec<String> },
    Human,
    Stop(&'static str),
}

#[must_use]
pub fn kind_key(status: &str) -> Option<Kind> {
    match status {
        "failed" => Some(Kind::Failed),
        "missing" => Some(Kind::Missing),
        "contradicted" => Some(Kind::Contradicted),
        "indeterminate" => Some(Kind::Indeterminate),
        _ => None,
    }
}

fn acted(engine: &Engine, plan: &Plan, done: &BTreeSet<&str>) -> bool {
    plan.steps.iter().any(|step| {
        done.contains(step.id.as_str())
            && step
                .capability
                .as_deref()
                .and_then(|id| engine.registry().get(id))
                .is_some_and(|c| c.effects.iter().any(|e| *e != Effect::Read))
    })
}

pub fn decide(
    engine: &Engine,
    plan: &Plan,
    statuses: &[(String, String)],
    tracker: &mut Tracker,
) -> Replan {
    let done: BTreeSet<&str> = statuses
        .iter()
        .filter(|(_, status)| matches!(status.as_str(), "done" | "replayed"))
        .map(|(step, _)| step.as_str())
        .collect();
    let mut attempts = Vec::new();
    for (step_id, status) in statuses {
        let Some(kind) = kind_key(status) else {
            continue;
        };
        let Some(step) = plan.steps.iter().find(|s| &s.id == step_id) else {
            continue;
        };
        let Some(capability) = step.capability.as_deref() else {
            continue;
        };
        let keys: Vec<&str> = step.args.keys().map(String::as_str).collect();
        if let Ok(attempt) = Attempt::new(capability, &keys, kind) {
            attempts.push(attempt);
        }
    }
    if attempts.is_empty() {
        return Replan::Nothing;
    }
    if acted(engine, plan, &done) {
        return Replan::Stop("effects_done");
    }
    match tracker.observe(&attempts) {
        None => Replan::Nothing,
        Some(Decision::Replan { exclude }) => Replan::Again { exclude },
        Some(Decision::Escalate(_)) => Replan::Human,
        Some(Decision::Stop(reason)) => Replan::Stop(reason.key()),
    }
}
