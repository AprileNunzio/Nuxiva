#![forbid(unsafe_code)]
pub mod error;
pub mod model;
pub mod rules;
pub mod schedule;
mod text;

use serde::Deserialize;

pub use error::{MeetingError, MeetingResult};
use model::{Meeting, Participant};

pub const MAX_INPUT: usize = 262_144;

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Event {
    Open {
        id: String,
        topic: String,
        chair: String,
        participants: Vec<Participant>,
        rounds_max: u32,
        budget_tokens: u64,
    },
    Post(rules::Post),
    Advance {
        from: String,
    },
    Close {
        from: String,
        text: String,
        #[serde(default)]
        force: bool,
    },
}

fn parse_state(state: &str) -> MeetingResult<Option<Meeting>> {
    if state.len() > MAX_INPUT {
        return Err(MeetingError::TooLarge);
    }
    if state.trim().is_empty() || state.trim() == "null" {
        return Ok(None);
    }
    serde_json::from_str(state)
        .map(Some)
        .map_err(|_| MeetingError::BadJson)
}

pub fn apply(state: &str, event: &str) -> MeetingResult<String> {
    if event.len() > MAX_INPUT || state.len() > MAX_INPUT {
        return Err(MeetingError::TooLarge);
    }
    let event: Event = serde_json::from_str(event).map_err(|_| MeetingError::BadOp)?;
    let mut meeting = match (parse_state(state)?, &event) {
        (
            None,
            Event::Open {
                id,
                topic,
                chair,
                participants,
                rounds_max,
                budget_tokens,
            },
        ) => rules::open(id, topic, chair, participants, *rounds_max, *budget_tokens)?,
        (Some(_), Event::Open { .. }) | (None, _) => return Err(MeetingError::BadOp),
        (Some(mut meeting), Event::Post(post)) => {
            rules::post(&mut meeting, post)?;
            meeting
        }
        (Some(mut meeting), Event::Advance { from }) => {
            rules::advance(&mut meeting, from)?;
            meeting
        }
        (Some(mut meeting), Event::Close { from, text, force }) => {
            rules::close(&mut meeting, from, text, *force)?;
            meeting
        }
    };
    meeting.participants.shrink_to_fit();
    serde_json::to_string(&meeting).map_err(|_| MeetingError::BadJson)
}

pub fn next_turns(state: &str) -> MeetingResult<String> {
    let meeting = parse_state(state)?.ok_or(MeetingError::BadOp)?;
    serde_json::to_string(&schedule::next(&meeting)).map_err(|_| MeetingError::BadJson)
}

#[cfg(test)]
mod tests;
