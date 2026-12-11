#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::process::ExitCode;

use serde::Deserialize;
use serde_json::{Value, json};
use tutor_core::{Deck, Fsrs, NewCard, Rating, TutorError, TutorResult, grade};

const MAX_JOB_BYTES: u64 = 16 << 20;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Job {
    Add {
        deck: Deck,
        today: i64,
        cards: Vec<NewCard>,
    },
    Due {
        deck: Deck,
        today: i64,
        #[serde(default)]
        topic: Option<String>,
        #[serde(default = "ten")]
        limit: usize,
    },
    Answer {
        deck: Deck,
        today: i64,
        id: u64,
        answer: String,
    },
    Rate {
        deck: Deck,
        today: i64,
        id: u64,
        rating: Rating,
    },
    Progress {
        deck: Deck,
        today: i64,
    },
}

fn ten() -> usize {
    10
}

fn checked(deck: Deck) -> TutorResult<Deck> {
    deck.validate()?;
    Ok(deck)
}

fn handle(job: Job) -> TutorResult<Value> {
    let fsrs = Fsrs::default();
    Ok(match job {
        Job::Add { deck, today, cards } => {
            let mut deck = checked(deck)?;
            let added = deck.add(&cards, today)?;
            json!({"status": "success", "added": added, "deck": deck})
        }
        Job::Due {
            deck,
            today,
            topic,
            limit,
        } => {
            let deck = checked(deck)?;
            let due: Vec<Value> = deck
                .due(today, topic.as_deref(), limit)
                .into_iter()
                .map(|c| json!({"id": c.id, "topic": c.topic, "front": c.front, "new": c.memory.is_none()}))
                .collect();
            json!({"status": "success", "due": due})
        }
        Job::Answer {
            deck,
            today,
            id,
            answer,
        } => {
            let mut deck = checked(deck)?;
            let expected = deck
                .cards
                .iter()
                .find(|c| c.id == id)
                .map(|c| c.back.clone())
                .ok_or(TutorError::UnknownCard)?;
            let verdict = grade(&expected, &answer);
            let review = deck.review(id, verdict.rating, today, &fsrs)?;
            json!({"status": "success", "verdict": verdict, "expected": expected, "review": review, "deck": deck})
        }
        Job::Rate {
            deck,
            today,
            id,
            rating,
        } => {
            let mut deck = checked(deck)?;
            let review = deck.review(id, rating, today, &fsrs)?;
            json!({"status": "success", "review": review, "deck": deck})
        }
        Job::Progress { deck, today } => {
            let deck = checked(deck)?;
            json!({"status": "success", "topics": deck.progress(today)})
        }
    })
}

fn run() -> TutorResult<Value> {
    let mut raw = String::new();
    std::io::stdin()
        .take(MAX_JOB_BYTES.saturating_add(1))
        .read_to_string(&mut raw)
        .map_err(|_| TutorError::Malformed)?;
    if u64::try_from(raw.len()).unwrap_or(u64::MAX) > MAX_JOB_BYTES {
        return Err(TutorError::Budget);
    }
    handle(serde_json::from_str(&raw).map_err(|_| TutorError::Malformed)?)
}

fn main() -> ExitCode {
    let (value, code) = match run() {
        Ok(value) => (value, ExitCode::SUCCESS),
        Err(error) => (
            json!({"status": "error", "error": error.to_string()}),
            ExitCode::from(2),
        ),
    };
    let mut out = std::io::stdout().lock();
    drop(writeln!(out, "{value}"));
    code
}
