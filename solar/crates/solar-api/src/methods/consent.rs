use serde::Deserialize;
use serde_json::{Value, json};
use solar_domain::{SolarError, SolarResult};
use solar_guard::{Actor as GuardActor, Answer, Scope};

use super::parse;
use crate::app::Api;
use crate::session::Session;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerParams {
    id: u64,
    answer: Choice,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Choice {
    Deny,
    Once,
    Session,
    Project,
}

pub fn pending(api: &Api) -> Value {
    json!({"pending": api.broker.pending()})
}

pub fn answer(api: &Api, session: &Session, params: Value) -> SolarResult<Value> {
    if session.actor != GuardActor::User {
        return Err(SolarError::denied("solar.error.api.consent_user_only"));
    }
    let p: AnswerParams = parse(params)?;
    let answer = match p.answer {
        Choice::Deny => Answer::Deny,
        Choice::Once => Answer::Allow(Scope::Once),
        Choice::Session => Answer::Allow(Scope::Session),
        Choice::Project => Answer::Allow(Scope::Project),
    };
    api.broker.answer(p.id, answer)?;
    Ok(json!({"ok": true}))
}
