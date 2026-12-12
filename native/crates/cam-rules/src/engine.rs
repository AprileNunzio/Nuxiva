use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use nuxiva_cam_event::SceneEvent;

use crate::action::Action;
use crate::context::{ArmMode, Context, Occupancy};
use crate::rule::Rule;
use crate::template::render;

pub const MAX_RULES: usize = 256;

pub type State = BTreeMap<String, u64>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fired {
    pub rule: String,
    pub name: String,
    pub actions: Vec<Action>,
}

fn listed(list: &[String], value: &str) -> bool {
    list.is_empty() || list.iter().any(|v| v == value)
}

fn matches(rule: &Rule, ctx: &Context, event: &SceneEvent) -> bool {
    let modes =
        rule.modes.is_empty() && ctx.mode != ArmMode::Disarmed || rule.modes.contains(&ctx.mode);
    let occupancy = match rule.occupancy {
        Occupancy::Any => true,
        Occupancy::Empty => !ctx.occupied,
        Occupancy::Occupied => ctx.occupied,
    };
    let kind = rule.kinds.is_empty() || rule.kinds.contains(&event.kind);
    let label = rule.labels.is_empty()
        || rule
            .labels
            .iter()
            .any(|l| event.label.to_lowercase().contains(&l.to_lowercase()));
    let window = rule.window.is_none_or(|w| w.contains(ctx.minute_of_day));
    rule.enabled
        && modes
        && occupancy
        && kind
        && label
        && window
        && event.confidence >= rule.min_confidence
        && listed(&rule.cameras, &event.camera)
        && listed(&rule.rooms, &event.room)
        && listed(&rule.zones, &event.zone)
}

fn localize(action: &Action, event: &SceneEvent) -> Action {
    match action {
        Action::Notify { text } => Action::Notify {
            text: render(text, event),
        },
        Action::Agent { agent, prompt } => Action::Agent {
            agent: agent.clone(),
            prompt: render(prompt, event),
        },
        other => other.clone(),
    }
}

pub fn evaluate(
    rules: &[Rule],
    ctx: &Context,
    event: &SceneEvent,
    state: &mut State,
) -> Vec<Fired> {
    let mut fired = Vec::new();
    for rule in rules.iter().take(MAX_RULES) {
        if rule.validate().is_err() || !matches(rule, ctx, event) {
            continue;
        }
        let cooldown = u64::from(rule.cooldown_s).saturating_mul(1000);
        let last = state.get(&rule.id).copied();
        if last.is_some_and(|at| ctx.now_ms.saturating_sub(at) < cooldown) {
            continue;
        }
        state.insert(rule.id.clone(), ctx.now_ms);
        fired.push(Fired {
            rule: rule.id.clone(),
            name: rule.name.clone(),
            actions: rule.actions.iter().map(|a| localize(a, event)).collect(),
        });
    }
    fired
}
