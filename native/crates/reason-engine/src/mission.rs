use capability_registry::Effect;
use reason_mission::{Breach, Contract, Done, Planned, Proof, Verdict};
use reason_plan::{Arg, Plan};

use crate::engine::Engine;

fn effect_key(effect: Effect) -> String {
    match effect {
        Effect::Read => "read",
        Effect::Write => "write",
        Effect::SendExternal => "send_external",
        Effect::Spend => "spend",
        Effect::Physical => "physical",
    }
    .to_owned()
}

fn path_shaped(value: &str) -> bool {
    value.starts_with('/')
        || value.starts_with("./")
        || value.starts_with("../")
        || value.starts_with('~')
        || value.contains("..")
}

fn planned(engine: &Engine, plan: &Plan) -> Vec<Planned> {
    plan.steps
        .iter()
        .map(|step| {
            let capability = step.capability.clone().unwrap_or_default();
            let effects = engine
                .registry()
                .get(&capability)
                .map(|c| c.effects.iter().copied().map(effect_key).collect())
                .unwrap_or_default();
            let paths = step
                .args
                .values()
                .filter_map(|arg| match arg {
                    Arg::Literal { value } if path_shaped(value) => Some(value.clone()),
                    _ => None,
                })
                .collect();
            Planned {
                capability,
                effects,
                paths,
            }
        })
        .collect()
}

#[must_use]
pub fn admit(engine: &Engine, contract: &Contract, plan: &Plan) -> Option<Breach> {
    contract.admit(&planned(engine, plan))
}

#[must_use]
pub fn judge(contract: &Contract, plan: &Plan, steps: &[(String, String, String)]) -> Verdict {
    let done: Vec<Done> = steps
        .iter()
        .filter(|(_, status, _)| matches!(status.as_str(), "done" | "replayed"))
        .filter_map(|(id, _, evidence)| {
            let capability = plan
                .steps
                .iter()
                .find(|s| &s.id == id)?
                .capability
                .clone()?;
            let proof = match evidence.as_str() {
                "verified" => Some(Proof::Verified),
                "unverified" => Some(Proof::Unverified),
                _ => None,
            };
            Some(Done { capability, proof })
        })
        .collect();
    contract.judge(&done)
}
