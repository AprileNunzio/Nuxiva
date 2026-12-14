use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PersonEpisode {
    pub slug: String,
    pub sightings: u32,
    pub last_room: String,
    pub last_seen_at: f64,
    pub co_present: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, Default)]
pub struct EpisodicIndex {
    people: BTreeMap<String, PersonEpisode>,
    total_cycles: u64,
    saved_llm_calls: u64,
}

impl EpisodicIndex {
    pub fn record_sighting(&mut self, slug: &str, room: &str, companions: &[String], now: f64) {
        let clean = slug.trim().to_ascii_lowercase();
        if clean.is_empty() {
            return;
        }
        let entry = self
            .people
            .entry(clean.clone())
            .or_insert_with(|| PersonEpisode {
                slug: clean.clone(),
                sightings: 0,
                last_room: String::new(),
                last_seen_at: 0.0,
                co_present: BTreeMap::new(),
            });
        entry.sightings = entry.sightings.saturating_add(1);
        entry.last_room = room.trim().to_ascii_lowercase();
        entry.last_seen_at = now;
        for peer in companions {
            let p = peer.trim().to_ascii_lowercase();
            if !p.is_empty() && p != clean {
                let count = entry.co_present.entry(p).or_insert(0);
                *count = count.saturating_add(1);
            }
        }
    }

    #[must_use]
    pub fn recall(&self, slug: &str) -> Option<&PersonEpisode> {
        self.people.get(&slug.trim().to_ascii_lowercase())
    }

    #[must_use]
    pub fn top_companions(&self, slug: &str, limit: usize) -> Vec<(String, u32)> {
        let Some(ep) = self.recall(slug) else {
            return Vec::new();
        };
        let mut pairs: Vec<(String, u32)> =
            ep.co_present.iter().map(|(k, &v)| (k.clone(), v)).collect();
        pairs.sort_by_key(|a| std::cmp::Reverse(a.1));
        pairs.truncate(limit);
        pairs
    }

    pub fn record_cycle(&mut self, saved_llm: bool) {
        self.total_cycles = self.total_cycles.saturating_add(1);
        if saved_llm {
            self.saved_llm_calls = self.saved_llm_calls.saturating_add(1);
        }
    }

    #[must_use]
    pub fn token_savings_pct(&self) -> f32 {
        if self.total_cycles == 0 {
            return 100.0;
        }
        #[allow(clippy::cast_precision_loss)]
        let pct = (self.saved_llm_calls as f32 * 100.0) / (self.total_cycles as f32);
        pct.clamp(0.0, 100.0)
    }

    #[must_use]
    pub const fn stats(&self) -> (u64, u64) {
        (self.total_cycles, self.saved_llm_calls)
    }
}
