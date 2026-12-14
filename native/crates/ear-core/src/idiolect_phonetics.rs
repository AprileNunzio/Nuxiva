pub const MAX_PHRASE_CHARS: usize = 80;

#[must_use]
pub fn phonetic_norm(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = true;
    for raw_ch in input.chars() {
        let ch = fold_accent(raw_ch.to_ascii_lowercase());
        if ch.is_ascii_alphanumeric() {
            let mapped = map_phonetic(ch);
            if mapped != '\0' {
                if !out.ends_with(mapped) {
                    out.push(mapped);
                }
                prev_space = false;
            }
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    let trimmed = out.trim();
    let mut words = Vec::new();
    for word in trimmed.split_whitespace() {
        let norm = normalize_token(word);
        if !norm.is_empty() {
            words.push(norm);
        }
    }
    words.join(" ")
}

fn fold_accent(ch: char) -> char {
    match ch {
        'à' | 'á' | 'â' | 'ä' | 'ã' => 'a',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

fn map_phonetic(ch: char) -> char {
    match ch {
        'h' => '\0',
        'q' | 'k' | 'g' => 'c',
        'd' => 't',
        'v' | 'b' => 'p',
        'z' => 's',
        'y' => 'i',
        other => other,
    }
}

fn normalize_token(token: &str) -> String {
    let mut s = token.replace("sc", "s");
    s = s.replace("gl", "l");
    s = s.replace("gn", "n");
    if s.len() > 4 && matches!(s.chars().last(), Some('a' | 'e' | 'i' | 'o' | 'u')) {
        s.pop();
    }
    s
}

#[must_use]
pub fn clean_phrase(raw: &str) -> Option<String> {
    let collapsed: String = raw
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string();
    let count = collapsed.chars().count();
    if !(2..=MAX_PHRASE_CHARS).contains(&count) {
        return None;
    }
    if collapsed.chars().any(char::is_control) {
        return None;
    }
    Some(collapsed)
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProsodyProfile {
    pub words_per_sec: f32,
    pub avg_pause_s: f32,
    pub samples: u32,
    pub dominant_lang: Option<String>,
}

impl Default for ProsodyProfile {
    fn default() -> Self {
        Self {
            words_per_sec: 2.6,
            avg_pause_s: 0.65,
            samples: 0,
            dominant_lang: None,
        }
    }
}

impl ProsodyProfile {
    pub fn observe(&mut self, words: u32, duration_s: f32, lang: Option<&str>) {
        if words == 0 || !duration_s.is_finite() || duration_s < 0.25 || duration_s > 60.0 {
            return;
        }
        #[allow(clippy::cast_precision_loss)]
        let rate = (words as f32 / duration_s).clamp(0.6, 7.0);
        let alpha = if self.samples < 5 { 0.35 } else { 0.15 };
        self.words_per_sec = self.words_per_sec * (1.0 - alpha) + rate * alpha;
        let pause_est = if rate < 1.8 {
            1.05
        } else if rate > 3.6 {
            0.52
        } else {
            0.68
        };
        self.avg_pause_s = self.avg_pause_s * (1.0 - alpha) + pause_est * alpha;
        self.samples = self.samples.saturating_add(1);
        if let Some(code) = lang {
            let trimmed = code.trim().to_ascii_lowercase();
            if trimmed.len() >= 2
                && trimmed.len() <= 5
                && trimmed.chars().all(|c| c.is_ascii_alphabetic())
            {
                self.dominant_lang = Some(trimmed);
            }
        }
    }

    #[must_use]
    pub fn recommended_end_silence_s(&self) -> f32 {
        if self.samples < 3 {
            return 0.65;
        }
        let target: f32 = if self.words_per_sec < 1.7 {
            1.10
        } else if self.words_per_sec < 2.2 {
            0.88
        } else if self.words_per_sec > 3.5 {
            0.50
        } else {
            0.65
        };
        target.clamp(0.45, 1.35)
    }
}
