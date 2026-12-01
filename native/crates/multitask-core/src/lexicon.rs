use std::collections::BTreeMap;
use std::fmt::Write;

use serde::{Deserialize, Serialize};

use crate::config::{BPS, Config};
use crate::error::{SplitError, SplitResult};
use crate::text::{fold, ratio_bps, tokens};

pub const KEY_BYTES: usize = 32;
pub const MAX_LANGS: usize = 64;
pub const MAX_STATE_BYTES: usize = 512 * 1024;
const MAX_COUNT: u32 = 100_000;
const FINGERPRINT_BYTES: usize = 12;
const UNDEFINED: &str = "und";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub hits: u32,
    pub misses: u32,
    pub touched: u32,
}

impl Evidence {
    #[must_use]
    pub fn weight_bps(&self) -> u32 {
        let total = u64::from(self.hits)
            .saturating_add(u64::from(self.misses))
            .saturating_add(2);
        ratio_bps(
            usize::try_from(self.hits).unwrap_or(usize::MAX),
            usize::try_from(total).unwrap_or(usize::MAX),
        )
    }

    fn mass(&self) -> u64 {
        u64::from(self.hits).saturating_add(u64::from(self.misses))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Language {
    pub samples: u32,
    pub entries: BTreeMap<String, Evidence>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lexicon {
    pub langs: BTreeMap<String, Language>,
}

#[derive(Debug, Clone)]
pub struct Keyed {
    key: [u8; KEY_BYTES],
}

impl Keyed {
    pub fn from_hex(raw: &str) -> SplitResult<Self> {
        let raw = raw.trim();
        if raw.len() != KEY_BYTES.saturating_mul(2) {
            return Err(SplitError::InvalidKey);
        }
        let mut key = [0_u8; KEY_BYTES];
        for (slot, pair) in key.iter_mut().zip(raw.as_bytes().chunks(2)) {
            let text = std::str::from_utf8(pair).map_err(|_| SplitError::InvalidKey)?;
            *slot = u8::from_str_radix(text, 16).map_err(|_| SplitError::InvalidKey)?;
        }
        if key.iter().all(|b| *b == 0) {
            return Err(SplitError::InvalidKey);
        }
        Ok(Self { key })
    }

    #[must_use]
    pub fn print(&self, token: &str) -> String {
        let hash = blake3::keyed_hash(&self.key, token.as_bytes());
        hash.as_bytes().iter().take(FINGERPRINT_BYTES).fold(
            String::with_capacity(FINGERPRINT_BYTES.saturating_mul(2)),
            |mut out, b| {
                let _ = write!(out, "{b:02x}");
                out
            },
        )
    }
}

pub fn language(raw: &str) -> SplitResult<String> {
    let lowered = raw.trim().to_ascii_lowercase().replace('_', "-");
    if lowered.is_empty() {
        return Ok(UNDEFINED.to_owned());
    }
    let mut parts = lowered.split('-');
    let primary = parts.next().unwrap_or_default();
    let primary_ok =
        (2..=3).contains(&primary.len()) && primary.chars().all(|c| c.is_ascii_lowercase());
    let rest_ok =
        parts.all(|p| (2..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphanumeric()));
    if primary_ok && rest_ok && lowered.len() <= 16 {
        Ok(primary.to_owned())
    } else {
        Err(SplitError::InvalidLanguage)
    }
}

impl Lexicon {
    pub fn from_json(raw: &str) -> SplitResult<Self> {
        if raw.len() > MAX_STATE_BYTES {
            return Err(SplitError::InvalidState);
        }
        if raw.trim().is_empty() {
            return Ok(Self::default());
        }
        let lexicon: Self = serde_json::from_str(raw).map_err(|_| SplitError::InvalidState)?;
        let valid_keys = lexicon
            .langs
            .keys()
            .all(|k| language(k).as_deref() == Ok(k.as_str()));
        if lexicon.langs.len() > MAX_LANGS || !valid_keys {
            return Err(SplitError::InvalidState);
        }
        Ok(lexicon)
    }

    pub fn to_json(&self) -> SplitResult<String> {
        serde_json::to_string(self).map_err(|_| SplitError::InvalidState)
    }

    #[must_use]
    pub fn samples(&self, lang: &str) -> u32 {
        self.langs.get(lang).map_or(0, |l| l.samples)
    }

    #[must_use]
    pub fn weight_bps(&self, lang: &str, print: &str) -> u32 {
        self.langs
            .get(lang)
            .and_then(|l| l.entries.get(print))
            .map_or(0, Evidence::weight_bps)
    }

    pub fn learn(
        &mut self,
        lang: &str,
        text: &str,
        gaps: Option<&[String]>,
        keyed: &Keyed,
        config: &Config,
    ) {
        if !self.langs.contains_key(lang) && self.langs.len() >= MAX_LANGS {
            return;
        }
        let entry = self.langs.entry(lang.to_owned()).or_default();
        entry.samples = entry.samples.saturating_add(1).min(MAX_COUNT);
        let clock = entry.samples;
        match gaps {
            Some(found) => {
                for token in found
                    .iter()
                    .take(config.max_gap_tokens.saturating_mul(config.max_tasks))
                {
                    let slot = entry.entries.entry(keyed.print(&fold(token))).or_default();
                    slot.hits = slot.hits.saturating_add(1).min(MAX_COUNT);
                    slot.touched = clock;
                }
            }
            None => {
                for token in tokens(&fold(text)) {
                    if let Some(slot) = entry.entries.get_mut(&keyed.print(&token.text)) {
                        slot.misses = slot.misses.saturating_add(1).min(MAX_COUNT);
                        slot.touched = clock;
                    }
                }
            }
        }
        evict(&mut entry.entries, config.lexicon_cap);
    }
}

fn evict(entries: &mut BTreeMap<String, Evidence>, cap: usize) {
    while entries.len() > cap {
        let weakest = entries
            .iter()
            .min_by_key(|(_, e)| (e.mass(), e.touched, BPS.saturating_sub(e.weight_bps())))
            .map(|(k, _)| k.clone());
        match weakest {
            Some(key) => {
                entries.remove(&key);
            }
            None => return,
        }
    }
}
