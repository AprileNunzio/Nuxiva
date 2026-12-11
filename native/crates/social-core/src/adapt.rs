use std::collections::HashSet;

use serde::Serialize;

use crate::count::is_url;
use crate::error::{SocialError, SocialResult};
use crate::platform::Platform;

pub const MAX_TEXT: usize = 20_000;
pub const MAX_THREAD: usize = 25;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Variant {
    pub platform: Platform,
    pub posts: Vec<String>,
    pub lengths: Vec<usize>,
    pub limit: usize,
    pub hashtags: Vec<String>,
    pub warnings: Vec<&'static str>,
}

#[must_use]
pub fn hashtag(raw: &str) -> Option<String> {
    let words: Vec<String> = raw
        .trim_start_matches('#')
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            chars
                .next()
                .map(|f| f.to_uppercase().chain(chars).collect())
                .unwrap_or_default()
        })
        .collect();
    let tag: String = words.concat();
    let length = tag.chars().count();
    ((2..=50).contains(&length) && !tag.chars().all(|c| c.is_ascii_digit()))
        .then(|| format!("#{tag}"))
}

#[must_use]
pub fn hashtags(raw: &[String], max: usize) -> Vec<String> {
    let mut seen = HashSet::new();
    raw.iter()
        .filter_map(|r| hashtag(r))
        .filter(|t| seen.insert(t.to_lowercase()))
        .take(max)
        .collect()
}

fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
        if !is_url(word) && word.ends_with(['.', '!', '?', ':', ';']) {
            out.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn pack(platform: Platform, text: &str, budget: usize) -> Vec<String> {
    let mut posts: Vec<String> = Vec::new();
    let mut current = String::new();
    let pieces: Vec<String> = sentences(text)
        .into_iter()
        .flat_map(|s| {
            if platform.length(&s) > budget {
                s.split(' ').map(str::to_owned).collect()
            } else {
                vec![s]
            }
        })
        .collect();
    for piece in pieces {
        let candidate = if current.is_empty() {
            piece.clone()
        } else {
            format!("{current} {piece}")
        };
        if platform.length(&candidate) <= budget {
            current = candidate;
        } else {
            if !current.is_empty() {
                posts.push(std::mem::take(&mut current));
            }
            current = if platform.length(&piece) > budget {
                piece.chars().take(budget).collect()
            } else {
                piece
            };
        }
    }
    if !current.is_empty() {
        posts.push(current);
    }
    posts
}

fn shorten(platform: Platform, text: &str, budget: usize) -> String {
    let mut out = String::new();
    for word in text.split_whitespace() {
        let candidate = if out.is_empty() {
            word.to_owned()
        } else {
            format!("{out} {word}")
        };
        if platform.length(&format!("{candidate}…")) > budget {
            break;
        }
        out = candidate;
    }
    format!("{out}…")
}

pub fn adapt(text: &str, platform: Platform, tags: &[String]) -> SocialResult<Variant> {
    let clean = text.trim();
    if clean.is_empty()
        || clean.chars().count() > MAX_TEXT
        || clean.chars().any(|c| c.is_control() && c != '\n')
    {
        return Err(SocialError::Invalid("text"));
    }
    let tags = hashtags(tags, platform.hashtags());
    let suffix = if tags.is_empty() {
        String::new()
    } else {
        format!("\n\n{}", tags.join(" "))
    };
    let limit = platform.limit();
    let mut warnings = Vec::new();
    if platform == Platform::Instagram && clean.split_whitespace().any(is_url) {
        warnings.push("instagram_links_not_clickable");
    }
    let whole = format!("{clean}{suffix}");
    let posts = if platform.length(&whole) <= limit {
        vec![whole]
    } else if platform.threads() {
        let budget = limit.saturating_sub(8);
        let mut parts = pack(platform, clean, budget);
        if parts.len() > MAX_THREAD {
            parts.truncate(MAX_THREAD);
            warnings.push("thread_truncated");
        }
        let total = parts.len();
        let mut numbered: Vec<String> = parts
            .iter()
            .enumerate()
            .map(|(i, p)| format!("{p} {}/{total}", i.saturating_add(1)))
            .collect();
        if let Some(last) = numbered.last_mut()
            && platform.length(&format!("{last}{suffix}")) <= limit
        {
            last.push_str(&suffix);
        }
        warnings.push("split_into_thread");
        numbered
    } else {
        warnings.push("shortened");
        vec![format!(
            "{}{suffix}",
            shorten(
                platform,
                clean,
                limit.saturating_sub(platform.length(&suffix))
            )
        )]
    };
    let lengths = posts.iter().map(|p| platform.length(p)).collect();
    Ok(Variant {
        platform,
        posts,
        lengths,
        limit,
        hashtags: tags,
        warnings,
    })
}
