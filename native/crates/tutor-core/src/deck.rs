use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{TutorError, TutorResult};
use crate::fsrs::{Fsrs, Memory, Rating, interval, retrievability};

pub const MAX_CARDS: usize = 20_000;
pub const MAX_FIELD: usize = 2_000;
pub const MAX_TOPIC: usize = 80;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub id: u64,
    pub topic: String,
    pub front: String,
    pub back: String,
    #[serde(default)]
    pub memory: Option<Memory>,
    #[serde(default)]
    pub due_day: i64,
    #[serde(default)]
    pub last_day: Option<i64>,
    #[serde(default)]
    pub reps: u32,
    #[serde(default)]
    pub lapses: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deck {
    #[serde(default = "retention")]
    pub retention: f64,
    #[serde(default)]
    pub next_id: u64,
    #[serde(default)]
    pub cards: Vec<Card>,
}

impl Default for Deck {
    fn default() -> Self {
        Self {
            retention: retention(),
            next_id: 0,
            cards: Vec::new(),
        }
    }
}

fn retention() -> f64 {
    0.9
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewCard {
    pub topic: String,
    pub front: String,
    pub back: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Review {
    pub id: u64,
    pub rating: Rating,
    pub due_day: i64,
    pub interval_days: u32,
    pub stability: f64,
    pub difficulty: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TopicProgress {
    pub topic: String,
    pub cards: usize,
    pub learned: usize,
    pub due: usize,
    pub recall: f64,
}

fn field(value: &str, max: usize, what: &'static str) -> TutorResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > max
        || trimmed.chars().any(|c| c.is_control() && c != '\n')
    {
        return Err(TutorError::Invalid(what));
    }
    Ok(trimmed.to_owned())
}

impl Deck {
    pub fn validate(&self) -> TutorResult<()> {
        if !(0.7..=0.97).contains(&self.retention) {
            return Err(TutorError::Invalid("retention"));
        }
        if self.cards.len() > MAX_CARDS {
            return Err(TutorError::Budget);
        }
        let mut seen = std::collections::HashSet::new();
        for card in &self.cards {
            if card.id >= self.next_id || !seen.insert(card.id) {
                return Err(TutorError::Invalid("card_id"));
            }
            field(&card.topic, MAX_TOPIC, "topic")?;
            field(&card.front, MAX_FIELD, "front")?;
            field(&card.back, MAX_FIELD, "back")?;
            if let Some(m) = card.memory
                && !(m.stability.is_finite()
                    && m.stability > 0.0
                    && (1.0..=10.0).contains(&m.difficulty))
            {
                return Err(TutorError::Invalid("memory"));
            }
        }
        Ok(())
    }

    pub fn add(&mut self, cards: &[NewCard], today: i64) -> TutorResult<Vec<u64>> {
        if self.cards.len().saturating_add(cards.len()) > MAX_CARDS {
            return Err(TutorError::Budget);
        }
        let mut ids = Vec::with_capacity(cards.len());
        let mut staged = Vec::with_capacity(cards.len());
        let mut next = self.next_id;
        for new in cards {
            let topic = field(&new.topic, MAX_TOPIC, "topic")?;
            let front = field(&new.front, MAX_FIELD, "front")?;
            let back = field(&new.back, MAX_FIELD, "back")?;
            if self
                .cards
                .iter()
                .chain(staged.iter())
                .any(|c: &Card| c.topic == topic && c.front == front)
            {
                continue;
            }
            staged.push(Card {
                id: next,
                topic,
                front,
                back,
                memory: None,
                due_day: today,
                last_day: None,
                reps: 0,
                lapses: 0,
            });
            ids.push(next);
            next = next.checked_add(1).ok_or(TutorError::Budget)?;
        }
        self.cards.extend(staged);
        self.next_id = next;
        Ok(ids)
    }

    #[must_use]
    pub fn due(&self, today: i64, topic: Option<&str>, limit: usize) -> Vec<&Card> {
        let mut due: Vec<&Card> = self
            .cards
            .iter()
            .filter(|c| c.due_day <= today && topic.is_none_or(|t| c.topic == t))
            .collect();
        due.sort_by_key(|c| (c.memory.is_none(), c.due_day, c.id));
        due.truncate(limit.min(100));
        due
    }

    pub fn review(
        &mut self,
        id: u64,
        rating: Rating,
        today: i64,
        fsrs: &Fsrs,
    ) -> TutorResult<Review> {
        let retention = self.retention;
        let card = self
            .cards
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or(TutorError::UnknownCard)?;
        let memory = match (card.memory, card.last_day) {
            (Some(m), Some(last)) => {
                let elapsed = today.saturating_sub(last).max(0);
                #[allow(clippy::cast_precision_loss)]
                let days = elapsed as f64;
                fsrs.next(m, days, rating)
            }
            _ => fsrs.first(rating),
        };
        let days = if rating == Rating::Again {
            1
        } else {
            interval(memory.stability, retention)
        };
        card.memory = Some(memory);
        card.last_day = Some(today);
        card.due_day = today.saturating_add(i64::from(days));
        card.reps = card.reps.saturating_add(1);
        if rating == Rating::Again && card.reps > 1 {
            card.lapses = card.lapses.saturating_add(1);
        }
        Ok(Review {
            id,
            rating,
            due_day: card.due_day,
            interval_days: days,
            stability: memory.stability,
            difficulty: memory.difficulty,
        })
    }

    #[must_use]
    pub fn progress(&self, today: i64) -> Vec<TopicProgress> {
        let mut topics: BTreeMap<&str, (usize, usize, usize, f64)> = BTreeMap::new();
        for card in &self.cards {
            let entry = topics.entry(card.topic.as_str()).or_insert((0, 0, 0, 0.0));
            entry.0 = entry.0.saturating_add(1);
            if card.due_day <= today {
                entry.2 = entry.2.saturating_add(1);
            }
            if let (Some(m), Some(last)) = (card.memory, card.last_day) {
                entry.1 = entry.1.saturating_add(1);
                #[allow(clippy::cast_precision_loss)]
                let elapsed = today.saturating_sub(last).max(0) as f64;
                entry.3 += retrievability(elapsed, m.stability);
            }
        }
        topics
            .into_iter()
            .map(|(topic, (cards, learned, due, sum))| {
                #[allow(clippy::cast_precision_loss)]
                let recall = if cards == 0 { 0.0 } else { sum / cards as f64 };
                TopicProgress {
                    topic: topic.to_owned(),
                    cards,
                    learned,
                    due,
                    recall: (recall * 1000.0).round() / 1000.0,
                }
            })
            .collect()
    }
}
