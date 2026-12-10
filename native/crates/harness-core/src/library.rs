use serde::{Deserialize, Serialize};

use crate::error::{HarnessError, HarnessResult};
use crate::screen::screen_text;

pub const MAX_LESSONS: usize = 256;
pub const MAX_LESSON_TEXT: usize = 1024;
pub const MAX_DOMAIN: usize = 64;
pub const MAX_LIBRARY_BYTES: usize = 512 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provenance {
    SelfClaimed,
    Verified,
    Human,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub domain: String,
    pub text: String,
    pub provenance: Provenance,
    pub gain: i32,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    lessons: Vec<Lesson>,
}

fn domain_ok(domain: &str) -> bool {
    !domain.is_empty()
        && domain.len() <= MAX_DOMAIN
        && domain.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
        })
}

impl Library {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn lessons(&self) -> &[Lesson] {
        &self.lessons
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.lessons.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lessons.is_empty()
    }

    pub fn add(&mut self, lesson: Lesson) -> HarnessResult<bool> {
        if !domain_ok(&lesson.domain) {
            return Err(HarnessError::InvalidName);
        }
        let text = lesson.text.trim();
        if text.is_empty() {
            return Err(HarnessError::EmptyContent);
        }
        if text.len() > MAX_LESSON_TEXT {
            return Err(HarnessError::TooLarge("lesson"));
        }
        screen_text(text)?;
        if self
            .lessons
            .iter()
            .any(|l| l.domain == lesson.domain && l.text == text)
        {
            return Ok(false);
        }
        if self.lessons.len() >= MAX_LESSONS {
            let victim = self
                .lessons
                .iter()
                .enumerate()
                .filter(|(_, l)| l.provenance != Provenance::Human)
                .min_by_key(|(_, l)| (l.provenance, l.gain))
                .map(|(index, _)| index)
                .ok_or(HarnessError::TooMany("lessons"))?;
            self.lessons.remove(victim);
        }
        self.lessons.push(Lesson {
            text: text.to_owned(),
            ..lesson
        });
        Ok(true)
    }

    pub fn promote(&mut self, index: usize, to: Provenance) -> HarnessResult<()> {
        let lesson = self
            .lessons
            .get_mut(index)
            .ok_or(HarnessError::MissingEntry)?;
        if to > lesson.provenance {
            lesson.provenance = to;
        }
        Ok(())
    }

    pub fn forget(&mut self, index: usize) -> HarnessResult<Lesson> {
        if index >= self.lessons.len() {
            return Err(HarnessError::MissingEntry);
        }
        Ok(self.lessons.remove(index))
    }

    pub fn for_domain<'a>(&'a self, domain: &'a str) -> impl Iterator<Item = &'a Lesson> {
        self.lessons.iter().filter(move |l| l.domain == domain)
    }

    pub fn to_json(&self) -> HarnessResult<String> {
        serde_json::to_string(self).map_err(|_| HarnessError::Parse)
    }

    pub fn from_json(bytes: &[u8]) -> HarnessResult<Self> {
        if bytes.len() > MAX_LIBRARY_BYTES {
            return Err(HarnessError::TooLarge("library"));
        }
        let parsed: Self = serde_json::from_slice(bytes).map_err(|_| HarnessError::Parse)?;
        let mut rebuilt = Self::new();
        for lesson in parsed.lessons {
            rebuilt.add(lesson)?;
        }
        Ok(rebuilt)
    }
}
