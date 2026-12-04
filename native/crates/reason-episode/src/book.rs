use reason_reward::Key;
use serde::{Deserialize, Serialize};

use crate::episode::{Episode, Verdict, judge};
use crate::error::{EpisodeError, EpisodeResult};

pub const MAX_KEYS: usize = 1_024;
pub const MAX_SHAPES: usize = 16;
pub const MIN_MISTAKES: usize = 3;
pub const DAILY_RUNS: u32 = 3;
pub const COOLDOWN_DAYS: u32 = 1;
pub const MAX_BOOK_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    oks: u32,
    unsure: u32,
    mistakes: u32,
    shapes: Vec<String>,
    last_run_day: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Slot {
    key: Key,
    entry: Entry,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trigger {
    pub key: Key,
    pub shapes: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Book {
    day: u32,
    runs_today: u32,
    slots: Vec<Slot>,
}

impl Book {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn roll(&mut self, day: u32) {
        if day > self.day {
            self.day = day;
            self.runs_today = 0;
        }
    }

    fn runs_on(&self, day: u32) -> u32 {
        if day > self.day { 0 } else { self.runs_today }
    }

    pub fn record(&mut self, episode: &Episode) -> EpisodeResult<Verdict> {
        episode.validate()?;
        self.roll(episode.day);
        let verdict = judge(episode);
        let position = if let Some(found) = self.slots.iter().position(|s| s.key == episode.key) {
            found
        } else {
            if self.slots.len() >= MAX_KEYS {
                return Err(EpisodeError::Full);
            }
            self.slots.push(Slot {
                key: episode.key.clone(),
                entry: Entry::default(),
            });
            self.slots.len().saturating_sub(1)
        };
        let Some(slot) = self.slots.get_mut(position) else {
            return Err(EpisodeError::Unknown);
        };
        let entry = &mut slot.entry;
        match verdict {
            Verdict::Ok => {
                entry.oks = entry.oks.saturating_add(1);
                entry.shapes.retain(|s| s != &episode.shape);
            }
            Verdict::Unsure => entry.unsure = entry.unsure.saturating_add(1),
            Verdict::Mistake => {
                entry.mistakes = entry.mistakes.saturating_add(1);
                if !entry.shapes.contains(&episode.shape) {
                    entry.shapes.push(episode.shape.clone());
                    if entry.shapes.len() > MAX_SHAPES {
                        entry.shapes.remove(0);
                    }
                }
            }
        }
        Ok(verdict)
    }

    #[must_use]
    pub fn ready(&self, day: u32) -> Vec<Trigger> {
        let budget = DAILY_RUNS.saturating_sub(self.runs_on(day));
        let mut due: Vec<&Slot> = self
            .slots
            .iter()
            .filter(|s| {
                s.entry.shapes.len() >= MIN_MISTAKES
                    && s.entry
                        .last_run_day
                        .is_none_or(|d| day.saturating_sub(d) >= COOLDOWN_DAYS)
            })
            .collect();
        due.sort_by(|a, b| {
            b.entry
                .shapes
                .len()
                .cmp(&a.entry.shapes.len())
                .then_with(|| a.key.cmp(&b.key))
        });
        due.into_iter()
            .take(usize::try_from(budget).unwrap_or(0))
            .map(|s| Trigger {
                key: s.key.clone(),
                shapes: s.entry.shapes.clone(),
            })
            .collect()
    }

    pub fn mark_run(&mut self, key: &Key, day: u32) -> EpisodeResult<()> {
        self.roll(day);
        if self.runs_on(day) >= DAILY_RUNS {
            return Err(EpisodeError::Capped);
        }
        let slot = self
            .slots
            .iter_mut()
            .find(|s| &s.key == key)
            .ok_or(EpisodeError::Unknown)?;
        slot.entry.last_run_day = Some(day);
        slot.entry.shapes.clear();
        self.runs_today = self.runs_today.saturating_add(1);
        Ok(())
    }

    #[must_use]
    pub fn stats(&self, key: &Key) -> Option<(u32, u32, u32)> {
        self.slots
            .iter()
            .find(|s| &s.key == key)
            .map(|s| (s.entry.oks, s.entry.unsure, s.entry.mistakes))
    }

    pub fn to_json(&self) -> EpisodeResult<String> {
        let text = serde_json::to_string(self)?;
        if text.len() > MAX_BOOK_BYTES {
            return Err(EpisodeError::Full);
        }
        Ok(text)
    }

    pub fn from_json(text: &str) -> EpisodeResult<Self> {
        if text.len() > MAX_BOOK_BYTES {
            return Err(EpisodeError::Full);
        }
        let book: Self = serde_json::from_str(text)?;
        if book.slots.len() > MAX_KEYS || book.runs_today > DAILY_RUNS {
            return Err(EpisodeError::Invalid("book"));
        }
        for slot in &book.slots {
            slot.key
                .validate()
                .map_err(|_| EpisodeError::Invalid("key"))?;
            if slot.entry.shapes.len() > MAX_SHAPES {
                return Err(EpisodeError::Invalid("shapes"));
            }
        }
        Ok(book)
    }
}
