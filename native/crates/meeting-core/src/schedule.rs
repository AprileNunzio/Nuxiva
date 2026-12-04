use crate::model::{Meeting, Status, Turn};
use crate::rules::owed;

#[must_use]
pub fn next(meeting: &Meeting) -> Vec<Turn> {
    if meeting.status != Status::Open {
        return Vec::new();
    }
    let mut turns: Vec<Turn> = owed(meeting)
        .into_iter()
        .map(|(speaker, id)| Turn {
            speaker,
            reason: "owes_answer",
            reply_to: Some(id),
        })
        .collect();
    if !turns.is_empty() {
        return turns;
    }
    for person in &meeting.participants {
        if person.id == meeting.chair {
            continue;
        }
        let spoke = meeting
            .messages
            .iter()
            .any(|m| m.round == meeting.round && m.from == person.id);
        if !spoke {
            turns.push(Turn {
                speaker: person.id.clone(),
                reason: "round_turn",
                reply_to: None,
            });
        }
    }
    if turns.is_empty() {
        turns.push(Turn {
            speaker: meeting.chair.clone(),
            reason: "chair_turn",
            reply_to: None,
        });
    }
    turns
}
