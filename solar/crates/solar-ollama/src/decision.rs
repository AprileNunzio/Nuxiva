use serde::Deserialize;
use serde_json::Value;
use solar_agents::{Decision, ToolCall};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Call {
    tool: String,
    #[serde(default)]
    args: Value,
}

#[must_use]
pub fn parse_decision(content: &str) -> Decision {
    let trimmed = content.trim();
    let candidate = trimmed
        .strip_prefix("```json")
        .and_then(|t| t.strip_suffix("```"))
        .map_or(trimmed, str::trim);
    match serde_json::from_str::<Call>(candidate) {
        Ok(call) if !call.tool.is_empty() => Decision::Call(ToolCall {
            name: call.tool,
            args: call.args,
        }),
        _ => Decision::Final(trimmed.to_owned()),
    }
}
