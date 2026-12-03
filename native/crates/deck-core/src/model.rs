use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
#[allow(clippy::struct_excessive_bools)]
pub struct Surface {
    pub key: String,
    pub widget: String,
    pub category: Option<String>,
    pub entities: Vec<String>,
    pub age_ms: u64,
    pub idle_ms: u64,
    pub fullscreen: bool,
    pub pinned: bool,
    pub essential: bool,
    pub holds: bool,
    pub stage: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Arrival {
    pub widget: String,
    pub category: Option<String>,
    pub entities: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Incoming {
    pub arrivals: Vec<Arrival>,
    pub category: Option<String>,
    pub entities: Vec<String>,
    pub visual: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Request {
    pub surfaces: Vec<Surface>,
    pub incoming: Incoming,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Replace,
    Pair,
    Park,
    Close,
    Keep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    SameWidget,
    SameContext,
    Engaged,
    Protected,
    HoldsMedia,
    Unrelated,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Decision {
    pub key: String,
    pub verdict: Verdict,
    pub reason: Reason,
    pub affinity_bps: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    Solo,
    Split,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Surface,
    Overlay,
    Caption,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outcome {
    pub decisions: Vec<Decision>,
    pub layout: Layout,
    pub answer: Answer,
    pub close: Vec<String>,
    pub release: Vec<String>,
    pub keep: Vec<String>,
}
