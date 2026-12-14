use crate::state::{OnboardingSession, Phase};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReasoningAction {
    AskConsent,
    DisambiguateTarget,
    AskSpelling,
    AskLastName,
    AskTopic,
    SilentObserve,
    CloseGracefully,
}

impl ReasoningAction {
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::AskConsent => "ask_consent",
            Self::DisambiguateTarget => "disambiguate_target",
            Self::AskSpelling => "ask_spelling",
            Self::AskLastName => "ask_last_name",
            Self::AskTopic => "ask_topic",
            Self::SilentObserve => "silent_observe",
            Self::CloseGracefully => "close_gracefully",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReasoningDecision {
    pub action: ReasoningAction,
    pub topic: String,
    pub uncertainty: f32,
    pub self_answered: Vec<String>,
    pub candidates: Vec<String>,
    pub collision_slugs: Vec<String>,
}

fn strip_accent(ch: char) -> char {
    match ch {
        'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

#[must_use]
pub fn phonetic_signature(raw: &str) -> String {
    let lower: String = raw
        .trim()
        .to_lowercase()
        .chars()
        .map(strip_accent)
        .filter(char::is_ascii_alphabetic)
        .collect();
    if lower.is_empty() {
        return String::new();
    }
    let normalized = lower
        .replace("ph", "f")
        .replace("ch", "k")
        .replace("ck", "k")
        .replace("qu", "k")
        .replace("th", "t");
    let chars: Vec<char> = normalized.chars().collect();
    let mut out = String::with_capacity(chars.len());
    let mut prev = '\0';
    for (idx, &ch) in chars.iter().enumerate() {
        if ch == 'h' {
            continue;
        }
        let next = chars.get(idx.saturating_add(1)).copied();
        let mapped = match ch {
            'c' => match next {
                Some('e' | 'i') => 's',
                _ => 'k',
            },
            'y' | 'j' => 'i',
            'w' => 'v',
            'x' | 'z' => 's',
            other => other,
        };
        if mapped != prev {
            out.push(mapped);
            prev = mapped;
        }
    }
    out
}

#[must_use]
pub fn levenshtein_distance(a: &str, b: &str) -> usize {
    let av: Vec<char> = a.chars().collect();
    let bv: Vec<char> = b.chars().collect();
    let n = bv.len();
    let mut prev: Vec<usize> = (0..=n).collect();
    let mut curr: Vec<usize> = vec![0; n.saturating_add(1)];
    for (i, &ca) in av.iter().enumerate() {
        if let Some(first) = curr.first_mut() {
            *first = i.saturating_add(1);
        }
        for (j, &cb) in bv.iter().enumerate() {
            let cost = usize::from(ca != cb);
            let del = prev.get(j.saturating_add(1)).copied().unwrap_or(usize::MAX);
            let ins = curr.get(j).copied().unwrap_or(usize::MAX);
            let sub = prev.get(j).copied().unwrap_or(usize::MAX);
            let best = del
                .saturating_add(1)
                .min(ins.saturating_add(1))
                .min(sub.saturating_add(cost));
            if let Some(cell) = curr.get_mut(j.saturating_add(1)) {
                *cell = best;
            }
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev.get(n).copied().unwrap_or(0)
}

fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => {
            let mut res = first.to_uppercase().to_string();
            res.push_str(chars.as_str());
            res
        }
        None => String::new(),
    }
}

#[must_use]
pub fn spelling_variants(name: &str) -> Vec<String> {
    let clean = name.trim();
    if clean.len() < 3 {
        return Vec::new();
    }
    let lower = clean.to_lowercase();
    let rules: &[(&str, &str)] = &[
        ("ka", "ca"),
        ("ca", "ka"),
        ("ko", "co"),
        ("co", "ko"),
        ("ku", "cu"),
        ("cu", "ku"),
        ("ki", "chi"),
        ("chi", "ki"),
        ("ke", "che"),
        ("che", "ke"),
        ("ph", "f"),
        ("f", "ph"),
        ("y", "i"),
        ("i", "y"),
        ("cr", "chr"),
        ("chr", "cr"),
        ("sara", "sarah"),
        ("sarah", "sara"),
    ];
    let mut variants = Vec::new();
    for &(from, to) in rules {
        if let Some(pos) = lower.find(from) {
            if from == "i" && pos == 0 {
                continue;
            }
            if from == "f" && pos > 0 {
                continue;
            }
            let mut candidate = String::with_capacity(lower.len().saturating_add(2));
            candidate.push_str(lower.get(..pos).unwrap_or_default());
            candidate.push_str(to);
            candidate.push_str(
                lower
                    .get(pos.saturating_add(from.len())..)
                    .unwrap_or_default(),
            );
            if candidate != lower && phonetic_signature(&candidate) == phonetic_signature(&lower) {
                let titled = capitalize_first(&candidate);
                if !variants.contains(&titled) {
                    variants.push(titled);
                }
            }
        }
    }
    if !variants.is_empty() {
        variants.insert(0, capitalize_first(&lower));
    }
    variants.truncate(2);
    variants
}

#[must_use]
pub fn detect_name_collisions(name: &str, existing: &[(String, String)]) -> Vec<String> {
    let target_sig = phonetic_signature(name);
    let target_low = name.trim().to_lowercase();
    if target_sig.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for (slug, existing_name) in existing {
        let first = existing_name.split_whitespace().next().unwrap_or("");
        let first_low = first.to_lowercase();
        let sig = phonetic_signature(first);
        if sig.is_empty() {
            continue;
        }
        if sig == target_sig || levenshtein_distance(&target_low, &first_low) <= 1 {
            hits.push(slug.clone());
        }
    }
    hits
}

const TOPIC_PRIORITY: &[(&str, f32)] = &[
    ("mood", 0.72),
    ("age_birthday", 0.68),
    ("food_taste", 0.65),
    ("music_taste", 0.62),
    ("hobbies_drinks", 0.54),
];

fn decision(
    action: ReasoningAction,
    topic: &str,
    uncertainty: f32,
    self_answered: Vec<String>,
    candidates: Vec<String>,
    collision_slugs: Vec<String>,
) -> ReasoningDecision {
    ReasoningDecision {
        action,
        topic: topic.to_string(),
        uncertainty,
        self_answered,
        candidates,
        collision_slugs,
    }
}

fn collect_self_answered(session: &OnboardingSession) -> Vec<String> {
    let mut self_answered = Vec::new();
    for tr in &session.observed_traits {
        self_answered.push(format!("vision:{tr}"));
    }
    if !session.relation_hint.is_empty() {
        self_answered.push(format!("relation:{}", session.relation_hint));
    }
    if session.locked_track_id.is_some() {
        self_answered.push("vision:single_target_locked".to_string());
    }
    self_answered
}

fn reason_active_step(
    session: &OnboardingSession,
    existing_people: &[(String, String)],
    last_utterance_words: usize,
    mut self_answered: Vec<String>,
) -> ReasoningDecision {
    if session.chat_opt_out {
        self_answered.push("social:user_prefers_quiet".to_string());
        return decision(
            ReasoningAction::SilentObserve,
            "",
            0.0,
            self_answered,
            Vec::new(),
            Vec::new(),
        );
    }
    let collisions = detect_name_collisions(&session.target_name, existing_people);
    let variants = spelling_variants(&session.target_name);
    if !collisions.is_empty()
        && !session.filled_slots.contains("last_name")
        && !session.asked_slots.contains("last_name")
    {
        return decision(
            ReasoningAction::AskLastName,
            "last_name",
            0.92,
            self_answered,
            variants,
            collisions,
        );
    }
    if variants.len() >= 2
        && !session.filled_slots.contains("spelling")
        && !session.asked_slots.contains("spelling")
    {
        return decision(
            ReasoningAction::AskSpelling,
            "spelling",
            0.84,
            self_answered,
            variants,
            collisions,
        );
    }
    if !session.should_ask_more() {
        return decision(
            ReasoningAction::SilentObserve,
            "",
            0.0,
            self_answered,
            Vec::new(),
            collisions,
        );
    }
    if last_utterance_words > 0 && last_utterance_words <= 2 && session.questions_asked >= 2 {
        self_answered.push("social:short_reply_pace_down".to_string());
        return decision(
            ReasoningAction::SilentObserve,
            "",
            0.2,
            self_answered,
            Vec::new(),
            collisions,
        );
    }
    for &(topic, weight) in TOPIC_PRIORITY {
        if session.filled_slots.contains(topic) || session.asked_slots.contains(topic) {
            self_answered.push(format!("slot:{topic}"));
            continue;
        }
        return decision(
            ReasoningAction::AskTopic,
            topic,
            weight,
            self_answered,
            Vec::new(),
            collisions,
        );
    }
    decision(
        ReasoningAction::CloseGracefully,
        "",
        0.0,
        self_answered,
        Vec::new(),
        collisions,
    )
}

#[must_use]
pub fn reason_next_step(
    session: &OnboardingSession,
    existing_people: &[(String, String)],
    last_utterance_words: usize,
) -> ReasoningDecision {
    let self_answered = collect_self_answered(session);
    match session.phase {
        Phase::DisambiguateTarget => decision(
            ReasoningAction::DisambiguateTarget,
            "target_face",
            0.95,
            self_answered,
            Vec::new(),
            Vec::new(),
        ),
        Phase::PendingConsent => decision(
            ReasoningAction::AskConsent,
            "consent",
            1.0,
            self_answered,
            Vec::new(),
            Vec::new(),
        ),
        Phase::Idle | Phase::Completed | Phase::Aborted => decision(
            ReasoningAction::CloseGracefully,
            "",
            0.0,
            self_answered,
            Vec::new(),
            Vec::new(),
        ),
        Phase::Active => reason_active_step(
            session,
            existing_people,
            last_utterance_words,
            self_answered,
        ),
    }
}
