use serde::{Deserialize, Serialize};

pub const MAX_QUERY: usize = 256;
const DAY_MS: u64 = 86_400_000;
const HOUR_MS: u64 = 3_600_000;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Query {
    pub labels: Vec<String>,
    pub from_ms: Option<u64>,
    pub to_ms: Option<u64>,
    pub words: Vec<String>,
}

const SYNONYMS: [(&str, &str); 14] = [
    ("persona", "person"),
    ("persone", "person"),
    ("uomo", "person"),
    ("donna", "person"),
    ("auto", "vehicle"),
    ("macchina", "vehicle"),
    ("veicolo", "vehicle"),
    ("moto", "vehicle"),
    ("cane", "animal"),
    ("gatto", "animal"),
    ("animale", "animal"),
    ("pacco", "package"),
    ("corriere", "package"),
    ("targa", "plate"),
];

const STOP: [&str; 8] = ["in", "il", "la", "di", "a", "al", "nel", "nella"];

fn start_of_day(now_ms: u64, offset_min: i64) -> u64 {
    let offset = offset_min.saturating_mul(60_000);
    let local = i64::try_from(now_ms)
        .unwrap_or(i64::MAX)
        .saturating_add(offset);
    let day = i64::try_from(DAY_MS).unwrap_or(i64::MAX);
    let floor = local.saturating_sub(local.rem_euclid(day));
    u64::try_from(floor.saturating_sub(offset)).unwrap_or(0)
}

#[must_use]
pub fn parse(text: &str, now_ms: u64, offset_min: i64) -> Query {
    let cut: String = text.chars().take(MAX_QUERY).collect();
    let lower = cut.to_lowercase();
    let mut q = Query::default();
    let today = start_of_day(now_ms, offset_min);
    let tokens: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    let has = |w: &str| tokens.contains(&w);
    if has("oggi") {
        q.from_ms = Some(today);
        q.to_ms = Some(now_ms);
    }
    if has("ieri") {
        q.from_ms = Some(today.saturating_sub(DAY_MS));
        q.to_ms = Some(today);
        if has("sera") {
            q.from_ms = Some(today.saturating_sub(DAY_MS).saturating_add(18 * HOUR_MS));
        }
    }
    if has("stanotte") {
        q.from_ms = Some(today.saturating_sub(6 * HOUR_MS));
        q.to_ms = Some(today.saturating_add(6 * HOUR_MS));
    }
    if has("ora") && has("ultima") {
        q.from_ms = Some(now_ms.saturating_sub(HOUR_MS));
        q.to_ms = Some(now_ms);
    }
    for t in &tokens {
        if let Some((_, label)) = SYNONYMS.iter().find(|(w, _)| w == t) {
            if !q.labels.iter().any(|l| l == label) {
                q.labels.push((*label).to_owned());
            }
        } else if !["oggi", "ieri", "sera", "stanotte", "ultima", "ora"].contains(t)
            && !STOP.contains(t)
            && t.chars().count() > 2
        {
            q.words.push((*t).to_owned());
        }
    }
    q
}
