use std::collections::BTreeSet;

use nuxiva_nvr_event::Event;
use nuxiva_nvr_notify::{discovery_payload, event_topic};
use serde::Serialize;

const MAX_MESSAGES: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Message {
    pub topic: String,
    pub payload: String,
    pub retain: bool,
}

#[must_use]
pub fn plan(events: &[Event], since_ms: u64, names: &dyn Fn(&str) -> String) -> Vec<Message> {
    let mut out = Vec::new();
    let mut announced: BTreeSet<(String, String)> = BTreeSet::new();
    for e in events
        .iter()
        .filter(|e| e.start_ms > since_ms)
        .take(MAX_MESSAGES)
    {
        let Some(topic) = event_topic(&e.camera, &e.label) else {
            continue;
        };
        if announced.insert((e.camera.clone(), e.label.clone())) {
            if let Some((disc_topic, body)) =
                discovery_payload(&e.camera, &e.label, &names(&e.camera))
            {
                out.push(Message {
                    topic: disc_topic,
                    payload: body,
                    retain: true,
                });
            }
        }
        let payload = serde_json::json!({
            "id": e.id,
            "camera": e.camera,
            "label": e.label,
            "score": e.score_permille,
            "start_ms": e.start_ms,
        });
        out.push(Message {
            topic: topic.clone(),
            payload: "on".to_owned(),
            retain: false,
        });
        out.push(Message {
            topic: format!("{topic}/info"),
            payload: payload.to_string(),
            retain: false,
        });
    }
    out
}
