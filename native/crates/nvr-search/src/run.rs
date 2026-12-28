use crate::parse::Query;
use crate::semantic::cosine_permille;

pub const MAX_RESULTS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Indexed {
    pub id: String,
    pub label: String,
    pub start_ms: u64,
    pub text: String,
    pub embedding: Option<Vec<i8>>,
}

#[must_use]
pub fn search(
    items: &[Indexed],
    query: &Query,
    probe: Option<&[i8]>,
    min_semantic: i32,
    limit: usize,
) -> Vec<(String, i32)> {
    let mut hits: Vec<(String, i32, u64)> = items
        .iter()
        .filter(|i| query.labels.is_empty() || query.labels.contains(&i.label))
        .filter(|i| query.from_ms.is_none_or(|f| i.start_ms >= f))
        .filter(|i| query.to_ms.is_none_or(|t| i.start_ms <= t))
        .filter_map(|i| {
            let text = i.text.to_lowercase();
            let words = query
                .words
                .iter()
                .filter(|w| text.contains(w.as_str()))
                .count();
            let word_score = i32::try_from(words).unwrap_or(0).saturating_mul(100);
            let semantic = match (probe, i.embedding.as_deref()) {
                (Some(p), Some(e)) => cosine_permille(p, e),
                _ => 0,
            };
            let needs_text = !query.words.is_empty() && probe.is_none();
            if (needs_text && words == 0)
                || (probe.is_some() && semantic < min_semantic && words == 0)
            {
                return None;
            }
            Some((
                i.id.clone(),
                word_score.saturating_add(semantic),
                i.start_ms,
            ))
        })
        .collect();
    hits.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));
    hits.into_iter()
        .take(limit.min(MAX_RESULTS))
        .map(|(id, score, _)| (id, score))
        .collect()
}
