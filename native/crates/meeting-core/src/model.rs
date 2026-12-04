use serde::{Deserialize, Serialize};

pub const MAX_PARTICIPANTS: usize = 64;
pub const MAX_MESSAGES: usize = 2000;
pub const MAX_TEXT: usize = 1200;
pub const MAX_REASONING: usize = 600;
pub const MAX_TOPIC: usize = 240;
pub const MAX_ID: usize = 64;
pub const MAX_ROUNDS: u32 = 50;
pub const MAX_BUDGET: u64 = 100_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Participant {
    pub id: String,
    pub role: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Position,
    Objection,
    Answer,
    Question,
    Evidence,
    Action,
    Decision,
    Summary,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    pub tool: String,
    pub key: String,
    pub verdict: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub id: u32,
    pub round: u32,
    pub from: String,
    pub kind: Kind,
    pub text: String,
    pub reasoning: String,
    pub reply_to: Option<u32>,
    pub to: Option<String>,
    pub tokens: u64,
    pub evidence: Option<Evidence>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Open,
    Closed,
    Exhausted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meeting {
    pub id: String,
    pub topic: String,
    pub chair: String,
    pub participants: Vec<Participant>,
    pub round: u32,
    pub rounds_max: u32,
    pub budget_tokens: u64,
    pub spent_tokens: u64,
    pub status: Status,
    pub messages: Vec<Message>,
    pub decisions: Vec<u32>,
    pub overridden: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Turn {
    pub speaker: String,
    pub reason: &'static str,
    pub reply_to: Option<u32>,
}

impl Meeting {
    #[must_use]
    pub fn is_participant(&self, who: &str) -> bool {
        self.participants.iter().any(|p| p.id == who)
    }

    #[must_use]
    pub fn message(&self, id: u32) -> Option<&Message> {
        self.messages.iter().find(|m| m.id == id)
    }
}
