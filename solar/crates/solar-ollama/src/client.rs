use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use serde_json::{Value, json};
use solar_agents::{Decision, ModelClient, Prompt, Trust};
use solar_domain::{SolarError, SolarResult};

use crate::decision::parse_decision;
use crate::http::post_json;

#[derive(Debug, Clone)]
pub struct OllamaConfig {
    pub addr: SocketAddr,
    pub model: String,
    pub extra_hosts: Vec<IpAddr>,
    pub timeout: Duration,
}

impl OllamaConfig {
    #[must_use]
    pub fn local(model: &str) -> Self {
        Self {
            addr: SocketAddr::from(([127, 0, 0, 1], 11434)),
            model: model.to_owned(),
            extra_hosts: Vec::new(),
            timeout: Duration::from_secs(120),
        }
    }
}

#[derive(Debug)]
pub struct OllamaClient {
    config: OllamaConfig,
}

impl OllamaClient {
    #[must_use]
    pub const fn new(config: OllamaConfig) -> Self {
        Self { config }
    }

    fn messages(prompt: &Prompt) -> Vec<Value> {
        prompt
            .segments
            .iter()
            .map(|s| {
                let role = match s.trust {
                    Trust::System => "system",
                    Trust::User => "user",
                    Trust::Tool => "tool",
                };
                json!({"role": role, "content": s.text})
            })
            .collect()
    }
}

impl ModelClient for OllamaClient {
    fn decide(&self, prompt: &Prompt) -> SolarResult<Decision> {
        let body = serde_json::to_vec(&json!({
            "model": self.config.model,
            "stream": false,
            "messages": Self::messages(prompt),
        }))
        .map_err(|e| SolarError::invalid("solar.error.ollama.encode").with_detail(e.to_string()))?;
        let raw = post_json(
            self.config.addr,
            &self.config.extra_hosts,
            "/api/chat",
            &body,
            self.config.timeout,
        )?;
        let value: Value = serde_json::from_slice(&raw).map_err(|e| {
            SolarError::invalid("solar.error.ollama.decode").with_detail(e.to_string())
        })?;
        let content = value
            .pointer("/message/content")
            .and_then(Value::as_str)
            .ok_or(SolarError::invalid("solar.error.ollama.response"))?;
        Ok(parse_decision(content))
    }
}
