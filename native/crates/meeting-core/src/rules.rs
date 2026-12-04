use serde::Deserialize;

use crate::error::{MeetingError, MeetingResult};
use crate::model::{
    Evidence, Kind, MAX_BUDGET, MAX_ID, MAX_MESSAGES, MAX_PARTICIPANTS, MAX_REASONING, MAX_ROUNDS,
    MAX_TEXT, MAX_TOPIC, Meeting, Message, Participant, Status,
};
use crate::text::{clean, ident};

const VERDICTS: [&str; 4] = ["pass", "marginal", "fail", "refer_to_professional"];

#[derive(Debug, Clone, Deserialize)]
pub struct Post {
    pub from: String,
    pub kind: Kind,
    pub text: String,
    #[serde(default)]
    pub reasoning: String,
    #[serde(default)]
    pub reply_to: Option<u32>,
    #[serde(default)]
    pub to: Option<String>,
    #[serde(default)]
    pub tokens: u64,
    #[serde(default)]
    pub evidence: Option<Evidence>,
}

pub fn open(
    id: &str,
    topic: &str,
    chair: &str,
    people: &[Participant],
    rounds_max: u32,
    budget: u64,
) -> MeetingResult<Meeting> {
    let id = ident(id, MAX_ID).ok_or(MeetingError::BadField("id"))?;
    let chair = ident(chair, MAX_ID).ok_or(MeetingError::BadField("chair"))?;
    let topic = clean(topic, MAX_TOPIC);
    if topic.is_empty() {
        return Err(MeetingError::BadField("topic"));
    }
    if rounds_max == 0 || rounds_max > MAX_ROUNDS {
        return Err(MeetingError::BadField("rounds"));
    }
    if budget == 0 || budget > MAX_BUDGET {
        return Err(MeetingError::BadField("budget"));
    }
    let mut participants: Vec<Participant> = Vec::new();
    for person in people {
        let pid = ident(&person.id, MAX_ID).ok_or(MeetingError::BadField("participant"))?;
        if participants.iter().any(|p| p.id == pid) {
            continue;
        }
        participants.push(Participant {
            id: pid,
            role: clean(&person.role, MAX_ID),
        });
    }
    if !participants.iter().any(|p| p.id == chair) {
        participants.insert(
            0,
            Participant {
                id: chair.clone(),
                role: "chair".to_owned(),
            },
        );
    }
    if participants.len() > MAX_PARTICIPANTS || participants.len() < 2 {
        return Err(MeetingError::BadField("participants"));
    }
    Ok(Meeting {
        id,
        topic,
        chair,
        participants,
        round: 1,
        rounds_max,
        budget_tokens: budget,
        spent_tokens: 0,
        status: Status::Open,
        messages: Vec::new(),
        decisions: Vec::new(),
        overridden: Vec::new(),
    })
}

#[must_use]
pub fn owed(meeting: &Meeting) -> Vec<(String, u32)> {
    let mut out = Vec::new();
    for msg in &meeting.messages {
        let debtor = match (msg.kind, msg.reply_to, &msg.to) {
            (Kind::Objection, Some(target), _) => meeting.message(target).map(|m| m.from.clone()),
            (Kind::Question, _, Some(to)) => Some(to.clone()),
            _ => None,
        };
        let Some(debtor) = debtor else { continue };
        let answered = meeting
            .messages
            .iter()
            .any(|a| a.kind == Kind::Answer && a.reply_to == Some(msg.id) && a.from == debtor);
        if !answered {
            out.push((debtor, msg.id));
        }
    }
    out
}

fn require_open(meeting: &Meeting) -> MeetingResult<()> {
    if meeting.status == Status::Open {
        Ok(())
    } else {
        Err(MeetingError::NotOpen)
    }
}

fn check_kind(meeting: &Meeting, post: &Post) -> MeetingResult<()> {
    let target = post
        .reply_to
        .map(|id| meeting.message(id).ok_or(MeetingError::NoSuchMessage))
        .transpose()?;
    let peer_ok = |who: &Option<String>| {
        who.as_deref()
            .is_some_and(|w| meeting.is_participant(w) && w != post.from)
    };
    match post.kind {
        Kind::Decision | Kind::Summary if post.from != meeting.chair => Err(MeetingError::NotChair),
        Kind::Position | Kind::Decision | Kind::Summary => Ok(()),
        Kind::Objection => match target {
            Some(t) if t.from != post.from => Ok(()),
            Some(_) => Err(MeetingError::NotAllowed("self_objection")),
            None => Err(MeetingError::BadField("reply_to")),
        },
        Kind::Question if peer_ok(&post.to) => Ok(()),
        Kind::Action
            if post
                .to
                .as_deref()
                .is_some_and(|w| meeting.is_participant(w)) =>
        {
            Ok(())
        }
        Kind::Question | Kind::Action => Err(MeetingError::BadField("to")),
        Kind::Evidence => match &post.evidence {
            Some(e)
                if ident(&e.tool, MAX_ID).is_some()
                    && ident(&e.key, MAX_ID).is_some()
                    && VERDICTS.contains(&e.verdict.as_str()) =>
            {
                Ok(())
            }
            _ => Err(MeetingError::BadField("evidence")),
        },
        Kind::Answer => {
            let target = target.ok_or(MeetingError::BadField("reply_to"))?;
            let debtor = match (target.kind, target.reply_to, &target.to) {
                (Kind::Objection, Some(of), _) => meeting.message(of).map(|m| m.from.as_str()),
                (Kind::Question, _, Some(to)) => Some(to.as_str()),
                _ => return Err(MeetingError::NotAllowed("answer_target")),
            };
            if debtor != Some(post.from.as_str()) {
                return Err(MeetingError::NotAllowed("answer_target"));
            }
            if owed(meeting)
                .iter()
                .any(|(who, id)| who == &post.from && Some(*id) == post.reply_to)
            {
                Ok(())
            } else {
                Err(MeetingError::NotAllowed("already_answered"))
            }
        }
    }
}

pub fn post(meeting: &mut Meeting, post: &Post) -> MeetingResult<u32> {
    require_open(meeting)?;
    if !meeting.is_participant(&post.from) {
        return Err(MeetingError::NotParticipant);
    }
    if meeting.messages.len() >= MAX_MESSAGES {
        return Err(MeetingError::Full);
    }
    let text = clean(&post.text, MAX_TEXT);
    if text.is_empty() {
        return Err(MeetingError::BadField("text"));
    }
    check_kind(meeting, post)?;
    let id = u32::try_from(meeting.messages.len()).map_or(u32::MAX, |n| n.saturating_add(1));
    meeting.messages.push(Message {
        id,
        round: meeting.round,
        from: post.from.clone(),
        kind: post.kind,
        text,
        reasoning: clean(&post.reasoning, MAX_REASONING),
        reply_to: post.reply_to,
        to: post.to.clone(),
        tokens: post.tokens,
        evidence: post.evidence.clone(),
    });
    if post.kind == Kind::Decision {
        meeting.decisions.push(id);
    }
    meeting.spent_tokens = meeting.spent_tokens.saturating_add(post.tokens);
    if meeting.spent_tokens > meeting.budget_tokens {
        meeting.status = Status::Exhausted;
    }
    Ok(id)
}

pub fn advance(meeting: &mut Meeting, from: &str) -> MeetingResult<()> {
    require_open(meeting)?;
    if from != meeting.chair {
        return Err(MeetingError::NotChair);
    }
    meeting.round = meeting.round.saturating_add(1);
    if meeting.round > meeting.rounds_max {
        meeting.status = Status::Exhausted;
    }
    Ok(())
}

pub fn close(meeting: &mut Meeting, from: &str, text: &str, force: bool) -> MeetingResult<u32> {
    require_open(meeting)?;
    if from != meeting.chair {
        return Err(MeetingError::NotChair);
    }
    let pending = owed(meeting);
    if !pending.is_empty() && !force {
        return Err(MeetingError::OpenObligations);
    }
    let decision = Post {
        from: from.to_owned(),
        kind: Kind::Decision,
        text: text.to_owned(),
        reasoning: String::new(),
        reply_to: None,
        to: None,
        tokens: 0,
        evidence: None,
    };
    let id = post(meeting, &decision)?;
    for (_, msg) in pending {
        if !meeting.overridden.contains(&msg) {
            meeting.overridden.push(msg);
        }
    }
    meeting.status = Status::Closed;
    Ok(id)
}
