use std::time::Duration;

use harness_core::{
    Candidate, Edit, Harness, HarnessError, HarnessResult, Library, Op, Proposer, Scope, Trace,
    screen_text,
};
use nuxiva_llm_client::LlmClient;
use serde_json::{Value, json};
use tokio::runtime::{Builder, Runtime};

use crate::config::loopback;
use crate::prompt::{MAX_REPLY_BYTES, RawCandidate, RawReply, SYSTEM, user_prompt};

const MAX_CANDIDATES: usize = 8;

pub struct OllamaProposer {
    client: LlmClient,
    model: String,
    runtime: Runtime,
}

impl std::fmt::Debug for OllamaProposer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OllamaProposer")
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}

fn fail(message: &str) -> HarnessError {
    HarnessError::Proposer(message.to_owned())
}

impl OllamaProposer {
    pub fn new(base: &str, model: &str, timeout: Duration) -> HarnessResult<Self> {
        if !loopback(base) {
            return Err(fail("model endpoint must be loopback"));
        }
        let client = LlmClient::new(base, timeout, Duration::from_secs(5))
            .map_err(|_| fail("invalid model endpoint"))?;
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| fail("runtime unavailable"))?;
        Ok(Self {
            client,
            model: model.to_owned(),
            runtime,
        })
    }
}

#[must_use]
pub fn parse_candidates(content: &str, scope: Scope, limit: usize) -> Vec<Candidate> {
    if content.len() > MAX_REPLY_BYTES {
        return Vec::new();
    }
    let Ok(reply) = serde_json::from_str::<RawReply>(content) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for value in reply.candidates.into_iter().take(limit.min(MAX_CANDIDATES)) {
        let Ok(raw) = serde_json::from_value::<RawCandidate>(value) else {
            continue;
        };
        let mut edits = Vec::new();
        let mut valid = true;
        for item in raw.edits {
            let op = match (item.op.as_str(), item.content) {
                ("set", Some(content)) if screen_text(&content).is_ok() => Op::Set { content },
                ("remove", None) => Op::Remove,
                _ => {
                    valid = false;
                    break;
                }
            };
            edits.push(Edit {
                component: item.component,
                name: item.name,
                op,
                rationale: item.rationale.unwrap_or_default(),
            });
        }
        let candidate = Candidate { scope, edits };
        if valid && candidate.validate().is_ok() {
            out.push(candidate);
        }
    }
    out
}

impl Proposer for OllamaProposer {
    fn propose(
        &self,
        base: &Harness,
        task: &str,
        baseline: &Trace,
        scope: Scope,
        library: &Library,
        count: usize,
    ) -> HarnessResult<Vec<Candidate>> {
        let body = json!({
            "model": self.model,
            "stream": false,
            "format": "json",
            "options": {"temperature": 0.4},
            "messages": [
                {"role": "system", "content": SYSTEM},
                {"role": "user", "content": user_prompt(base, task, baseline, scope, library.lessons(), count)},
            ],
        });
        let reply = self
            .runtime
            .block_on(self.client.post_json("api/chat", &body, None))
            .map_err(|_| fail("model request failed"))?;
        if reply.status != 200 {
            return Err(fail("model returned an error status"));
        }
        let parsed: Value =
            serde_json::from_str(&reply.body).map_err(|_| fail("malformed model reply"))?;
        let content = parsed
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(Value::as_str)
            .ok_or_else(|| fail("model reply has no content"))?;
        Ok(parse_candidates(content, scope, count))
    }
}
