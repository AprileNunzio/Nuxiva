#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::process::ExitCode;

use serde::{Deserialize, Serialize};

use nuxiva_cam_event::SceneEvent;
use nuxiva_cam_rules::engine::MAX_RULES;
use nuxiva_cam_rules::{Context, Fired, Rule, RuleError, State, evaluate};

const MAX_INPUT: u64 = 2_097_152;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    rules: Vec<Rule>,
    context: Context,
    event: SceneEvent,
    #[serde(default)]
    state: State,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    rules: Vec<Rule>,
}

#[derive(Serialize)]
struct Problem {
    id: String,
    code: &'static str,
}

#[derive(Serialize)]
struct Output {
    fired: Vec<Fired>,
    state: State,
}

fn emit(body: &str) -> ExitCode {
    match writeln!(std::io::stdout().lock(), "{body}") {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(1),
    }
}

fn short(id: &str) -> String {
    id.chars().take(40).collect()
}

fn validate(raw: &str) -> ExitCode {
    let Ok(check) = serde_json::from_str::<Check>(raw) else {
        return ExitCode::from(2);
    };
    let mut seen = BTreeSet::new();
    let mut problems = Vec::new();
    for rule in &check.rules {
        if !seen.insert(rule.id.clone()) {
            problems.push(Problem {
                id: short(&rule.id),
                code: RuleError::Duplicate.code(),
            });
        } else if let Err(e) = rule.validate() {
            problems.push(Problem {
                id: short(&rule.id),
                code: e.code(),
            });
        }
    }
    if check.rules.len() > MAX_RULES {
        problems.push(Problem {
            id: String::new(),
            code: RuleError::Limits.code(),
        });
    }
    serde_json::to_string(&problems).map_or(ExitCode::from(1), |body| emit(&body))
}

fn run(raw: &str) -> ExitCode {
    let Ok(mut input) = serde_json::from_str::<Input>(raw) else {
        return ExitCode::from(2);
    };
    if input.event.validate().is_err() {
        return ExitCode::from(3);
    }
    let fired = evaluate(&input.rules, &input.context, &input.event, &mut input.state);
    serde_json::to_string(&Output {
        fired,
        state: input.state,
    })
    .map_or(ExitCode::from(1), |body| emit(&body))
}

fn main() -> ExitCode {
    let mut raw = String::new();
    if std::io::stdin()
        .take(MAX_INPUT)
        .read_to_string(&mut raw)
        .is_err()
    {
        return ExitCode::from(2);
    }
    if std::env::args().nth(1).as_deref() == Some("validate") {
        validate(&raw)
    } else {
        run(&raw)
    }
}
