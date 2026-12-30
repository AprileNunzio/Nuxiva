use serde::Deserialize;
use serde_json::{Value, json};
use solar_domain::{ConversationId, Message, Role, SolarResult};

use super::{parse, project_id};
use crate::app::Api;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    project: String,
    title: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ByProject {
    project: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ByConversation {
    project: String,
    conversation: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Send {
    project: String,
    conversation: String,
    text: String,
}

fn message(m: &Message) -> Value {
    json!({"id": m.id.to_string(), "role": m.role, "text": m.text.as_str(), "at_ms": m.at_ms})
}

pub fn create(api: &Api, params: Value) -> SolarResult<Value> {
    let p: Create = parse(params)?;
    let mut chats = api.chats(project_id(&p.project)?)?;
    let c = chats.create(&p.title)?;
    Ok(json!({"id": c.id.to_string(), "title": c.title.as_str(), "created_ms": c.created_ms}))
}

pub fn list(api: &Api, params: Value) -> SolarResult<Value> {
    let p: ByProject = parse(params)?;
    let chats = api.chats(project_id(&p.project)?)?;
    let listing = chats.list_with_damage()?;
    Ok(json!({
        "conversations": listing.readable.iter().map(|c| json!({"id": c.id.to_string(), "title": c.title.as_str(), "created_ms": c.created_ms})).collect::<Vec<_>>(),
        "damaged": listing.damaged.iter().map(|d| json!({"id": d.id.to_string(), "reason": d.reason})).collect::<Vec<_>>(),
    }))
}

pub fn load(api: &Api, params: Value) -> SolarResult<Value> {
    let p: ByConversation = parse(params)?;
    let chats = api.chats(project_id(&p.project)?)?;
    let items = chats.load(ConversationId::parse(&p.conversation)?)?;
    Ok(json!({"messages": items.iter().map(message).collect::<Vec<_>>()}))
}

pub fn send(api: &Api, params: Value) -> SolarResult<Value> {
    let p: Send = parse(params)?;
    let mut chats = api.chats(project_id(&p.project)?)?;
    let m = chats.append(ConversationId::parse(&p.conversation)?, Role::User, &p.text)?;
    Ok(message(&m))
}

pub fn reply(api: &Api, params: Value) -> SolarResult<Value> {
    let p: Send = parse(params)?;
    let mut chats = api.chats(project_id(&p.project)?)?;
    let m = chats.append(
        ConversationId::parse(&p.conversation)?,
        Role::Assistant,
        &p.text,
    )?;
    Ok(message(&m))
}
