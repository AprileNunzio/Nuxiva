use serde::{Deserialize, Serialize};

use crate::error::{PilotError, PilotResult};
use crate::guard::is_sensitive_app;
use crate::sanitizer::scrub_pii;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiNode {
    pub id: String,
    pub role: String,
    pub label: String,
    pub clickable: bool,
    pub is_password: bool,
    pub bounds: UiBounds,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PilotPlan {
    ClickNode {
        node_id: String,
        sanitized_label: String,
    },
    RequestSingleWindowVision {
        reason: String,
        bounds: UiBounds,
    },
}

pub fn plan_target(
    app_id: &str,
    window_title: &str,
    nodes: &[UiNode],
    query_label: &str,
) -> PilotResult<PilotPlan> {
    if is_sensitive_app(app_id, window_title) {
        return Err(PilotError::PolicyDenied(String::from(
            "sensitive_app_blocked",
        )));
    }

    let needle = query_label.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return Err(PilotError::InvalidInput(String::from("empty_target_query")));
    }

    for node in nodes {
        if node.is_password {
            continue;
        }
        if !node.clickable {
            continue;
        }
        let clean = scrub_pii(&node.label).sanitized_text;
        if clean.to_ascii_lowercase().contains(&needle) {
            return Ok(PilotPlan::ClickNode {
                node_id: node.id.clone(),
                sanitized_label: clean,
            });
        }
    }

    if let Some(unlabeled) = nodes
        .iter()
        .find(|n| n.clickable && !n.is_password && n.label.trim().is_empty())
    {
        return Ok(PilotPlan::RequestSingleWindowVision {
            reason: String::from("unlabeled_interactive_node"),
            bounds: unlabeled.bounds.clone(),
        });
    }

    Err(PilotError::InvalidInput(String::from(
        "target_node_not_found",
    )))
}
