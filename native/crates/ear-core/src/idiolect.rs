use std::collections::HashMap;

pub use crate::idiolect_phonetics::{
    MAX_PHRASE_CHARS, ProsodyProfile, clean_phrase, phonetic_norm,
};
use crate::speaker::valid_slug;

pub const MAX_PROFILES: usize = 64;
pub const MAX_ENTRIES_PER_PROFILE: usize = 128;
pub const MIN_AUTO_CONFIRMATIONS: u32 = 2;
pub const MIN_ACTIVE_CONFIDENCE: f32 = 0.60;
pub const DEFAULT_GUEST_TTL_S: f64 = 48.0 * 3600.0;
pub const REPAIR_WINDOW_S: f64 = 15.0;

#[derive(Debug, Clone, PartialEq)]
pub struct IdiolectEntry {
    pub spoken: String,
    pub spoken_key: String,
    pub canonical: String,
    pub confirmations: u32,
    pub rejections: u32,
    pub confidence: f32,
    pub approved: bool,
    pub source: String,
    pub updated_at: f64,
}

impl IdiolectEntry {
    #[must_use]
    pub fn is_active(&self) -> bool {
        if self.approved {
            return true;
        }
        self.confirmations >= MIN_AUTO_CONFIRMATIONS
            && self.confidence >= MIN_ACTIVE_CONFIDENCE
            && self.confirmations >= self.rejections.saturating_mul(2).saturating_add(2)
    }

    fn recompute_confidence(&mut self) {
        let c = f64::from(self.confirmations);
        let r = f64::from(self.rejections);
        let score = (c + 0.5) / (c + r + 1.5);
        #[allow(clippy::cast_possible_truncation)]
        {
            self.confidence = (score as f32).clamp(0.0, 1.0);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerIdiolect {
    pub slug: String,
    pub is_guest: bool,
    pub expires_at: Option<f64>,
    pub entries: Vec<IdiolectEntry>,
    pub prosody: ProsodyProfile,
}

impl SpeakerIdiolect {
    #[must_use]
    pub fn new(slug: String, is_guest: bool, now: f64) -> Self {
        Self {
            slug,
            is_guest,
            expires_at: if is_guest {
                Some(now + DEFAULT_GUEST_TTL_S)
            } else {
                None
            },
            entries: Vec::new(),
            prosody: ProsodyProfile::default(),
        }
    }

    #[must_use]
    pub fn is_expired(&self, now: f64) -> bool {
        self.expires_at.is_some_and(|exp| now >= exp)
    }

    pub fn observe_mapping(
        &mut self,
        spoken_raw: &str,
        canonical_raw: &str,
        source: &str,
        approved: bool,
        now: f64,
    ) -> bool {
        let Some(spoken) = clean_phrase(spoken_raw) else {
            return false;
        };
        let Some(canonical) = clean_phrase(canonical_raw) else {
            return false;
        };
        if spoken.eq_ignore_ascii_case(&canonical) {
            return false;
        }
        let spoken_key = phonetic_norm(&spoken);
        if spoken_key.is_empty() {
            return false;
        }
        if self.is_guest {
            self.expires_at = Some(now + DEFAULT_GUEST_TTL_S);
        }
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|e| e.spoken_key == spoken_key && e.canonical.eq_ignore_ascii_case(&canonical))
        {
            existing.confirmations = existing.confirmations.saturating_add(1);
            existing.approved = existing.approved || approved;
            existing.updated_at = now;
            existing.source = source.chars().take(24).collect();
            existing.recompute_confidence();
            return true;
        }
        if self.entries.len() >= MAX_ENTRIES_PER_PROFILE {
            if let Some((idx, _)) = self
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| !e.approved)
                .min_by(|(_, a), (_, b)| a.confidence.total_cmp(&b.confidence))
            {
                self.entries.remove(idx);
            } else {
                return false;
            }
        }
        let mut entry = IdiolectEntry {
            spoken,
            spoken_key,
            canonical,
            confirmations: 1,
            rejections: 0,
            confidence: 0.5,
            approved,
            source: source.chars().take(24).collect(),
            updated_at: now,
        };
        entry.recompute_confidence();
        self.entries.push(entry);
        true
    }

    pub fn approve(&mut self, spoken_raw: &str, now: f64) -> bool {
        let key = phonetic_norm(spoken_raw);
        if key.is_empty() {
            return false;
        }
        if let Some(entry) = self.entries.iter_mut().find(|e| e.spoken_key == key) {
            entry.approved = true;
            entry.confirmations = entry.confirmations.saturating_add(1);
            entry.updated_at = now;
            entry.recompute_confidence();
            return true;
        }
        false
    }

    pub fn reject(&mut self, spoken_raw: &str, now: f64) -> bool {
        let key = phonetic_norm(spoken_raw);
        if key.is_empty() {
            return false;
        }
        if let Some(entry) = self.entries.iter_mut().find(|e| e.spoken_key == key) {
            entry.rejections = entry.rejections.saturating_add(1);
            entry.approved = false;
            entry.updated_at = now;
            entry.recompute_confidence();
            return true;
        }
        false
    }

    pub fn remove(&mut self, spoken_raw: &str) -> bool {
        let key = phonetic_norm(spoken_raw);
        let before = self.entries.len();
        self.entries
            .retain(|e| e.spoken_key != key && !e.spoken.eq_ignore_ascii_case(spoken_raw.trim()));
        self.entries.len() < before
    }

    #[must_use]
    pub fn apply(&self, text: &str) -> (String, Vec<(String, String)>) {
        let tokens: Vec<&str> = text.split_whitespace().collect();
        if tokens.is_empty() {
            return (String::new(), Vec::new());
        }
        let mut active: Vec<&IdiolectEntry> =
            self.entries.iter().filter(|e| e.is_active()).collect();
        if active.is_empty() {
            return (tokens.join(" "), Vec::new());
        }
        active.sort_by(|a, b| {
            let la = a.spoken_key.split_whitespace().count();
            let lb = b.spoken_key.split_whitespace().count();
            lb.cmp(&la)
                .then_with(|| b.confidence.total_cmp(&a.confidence))
        });

        let mut out_tokens: Vec<String> = Vec::with_capacity(tokens.len());
        let mut applied: Vec<(String, String)> = Vec::new();
        let mut idx = 0_usize;
        while idx < tokens.len() {
            let mut matched = false;
            for entry in &active {
                let span = entry.spoken_key.split_whitespace().count();
                if span == 0 || idx.saturating_add(span) > tokens.len() {
                    continue;
                }
                let slice = tokens
                    .get(idx..idx.saturating_add(span))
                    .unwrap_or_default();
                let phrase = slice.join(" ");
                if phonetic_norm(&phrase) == entry.spoken_key {
                    out_tokens.push(entry.canonical.clone());
                    applied.push((phrase, entry.canonical.clone()));
                    idx = idx.saturating_add(span);
                    matched = true;
                    break;
                }
            }
            if !matched {
                if let Some(tok) = tokens.get(idx) {
                    out_tokens.push((*tok).to_string());
                }
                idx = idx.saturating_add(1);
            }
        }
        (out_tokens.join(" "), applied)
    }

    #[must_use]
    pub fn hotwords(&self, limit: usize) -> Vec<String> {
        let mut active: Vec<&IdiolectEntry> =
            self.entries.iter().filter(|e| e.is_active()).collect();
        active.sort_by(|a, b| b.confidence.total_cmp(&a.confidence));
        let mut out = Vec::new();
        for entry in active.into_iter().take(limit) {
            if !out.contains(&entry.canonical) {
                out.push(entry.canonical.clone());
            }
        }
        out
    }
}

#[derive(Debug, Default)]
pub struct IdiolectBook {
    profiles: HashMap<String, SpeakerIdiolect>,
}

impl IdiolectBook {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn prune_expired(&mut self, now: f64) -> usize {
        let before = self.profiles.len();
        self.profiles.retain(|_, p| !p.is_expired(now));
        before.saturating_sub(self.profiles.len())
    }

    pub fn observe(
        &mut self,
        slug: &str,
        spoken: &str,
        canonical: &str,
        source: &str,
        approved: bool,
        now: f64,
    ) -> bool {
        if !valid_slug(slug) {
            return false;
        }
        let is_guest = slug.starts_with("guest-");
        if !self.profiles.contains_key(slug) && self.profiles.len() >= MAX_PROFILES {
            self.prune_expired(now);
            if self.profiles.len() >= MAX_PROFILES {
                return false;
            }
        }
        let profile = self
            .profiles
            .entry(slug.to_string())
            .or_insert_with(|| SpeakerIdiolect::new(slug.to_string(), is_guest, now));
        profile.observe_mapping(spoken, canonical, source, approved, now)
    }

    pub fn observe_prosody(
        &mut self,
        slug: &str,
        words: u32,
        duration_s: f32,
        lang: Option<&str>,
        now: f64,
    ) -> bool {
        if !valid_slug(slug) {
            return false;
        }
        let is_guest = slug.starts_with("guest-");
        if !self.profiles.contains_key(slug) && self.profiles.len() >= MAX_PROFILES {
            return false;
        }
        let profile = self
            .profiles
            .entry(slug.to_string())
            .or_insert_with(|| SpeakerIdiolect::new(slug.to_string(), is_guest, now));
        profile.prosody.observe(words, duration_s, lang);
        true
    }

    pub fn detect_repair(
        &mut self,
        slug: &str,
        prev_text: &str,
        prev_ts: f64,
        curr_text: &str,
        curr_ts: f64,
    ) -> bool {
        if !valid_slug(slug) || !prev_ts.is_finite() || !curr_ts.is_finite() {
            return false;
        }
        let delta = curr_ts - prev_ts;
        if delta <= 0.0 || delta > REPAIR_WINDOW_S {
            return false;
        }
        let prev_words: Vec<&str> = prev_text.split_whitespace().collect();
        let curr_words: Vec<&str> = curr_text.split_whitespace().collect();
        if prev_words.is_empty() || prev_words.len() != curr_words.len() || prev_words.len() > 8 {
            return false;
        }
        let mut diffs = Vec::new();
        for (a, b) in prev_words.iter().zip(&curr_words) {
            if phonetic_norm(a) != phonetic_norm(b) {
                diffs.push((*a, *b));
            }
        }
        if diffs.len() == 1 {
            if let Some((spoken, canonical)) = diffs.first() {
                return self.observe(slug, spoken, canonical, "repair", false, curr_ts);
            }
        }
        false
    }

    #[must_use]
    pub fn apply(&self, slug: &str, text: &str, now: f64) -> (String, Vec<(String, String)>) {
        let Some(profile) = self.profiles.get(slug) else {
            return (text.to_string(), Vec::new());
        };
        if profile.is_expired(now) {
            return (text.to_string(), Vec::new());
        }
        profile.apply(text)
    }

    #[must_use]
    pub fn end_silence(&self, slug: &str, now: f64) -> f32 {
        self.profiles
            .get(slug)
            .filter(|p| !p.is_expired(now))
            .map_or(0.65, |p| p.prosody.recommended_end_silence_s())
    }

    #[must_use]
    pub fn hotwords(&self, slug: &str, limit: usize, now: f64) -> Vec<String> {
        self.profiles
            .get(slug)
            .filter(|p| !p.is_expired(now))
            .map_or_else(Vec::new, |p| p.hotwords(limit))
    }

    pub fn approve(&mut self, slug: &str, spoken: &str, now: f64) -> bool {
        self.profiles
            .get_mut(slug)
            .is_some_and(|p| p.approve(spoken, now))
    }

    pub fn reject(&mut self, slug: &str, spoken: &str, now: f64) -> bool {
        self.profiles
            .get_mut(slug)
            .is_some_and(|p| p.reject(spoken, now))
    }

    pub fn remove(&mut self, slug: &str, spoken: &str) -> bool {
        self.profiles
            .get_mut(slug)
            .is_some_and(|p| p.remove(spoken))
    }

    pub fn delete_profile(&mut self, slug: &str) -> bool {
        self.profiles.remove(slug).is_some()
    }

    #[must_use]
    pub fn profiles(&self) -> &HashMap<String, SpeakerIdiolect> {
        &self.profiles
    }

    pub fn insert_profile(&mut self, profile: SpeakerIdiolect) {
        if valid_slug(&profile.slug) && self.profiles.len() < MAX_PROFILES {
            self.profiles.insert(profile.slug.clone(), profile);
        }
    }
}
