use solar_domain::{SolarError, SolarResult};

pub const MAX_TRANSCRIPT_CHARS: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    It,
    En,
    Fr,
    Es,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    Stop,
    Confirm,
    Cancel,
    NewProject,
    Unknown,
}

const TABLE: [(Intent, [&[&str]; 4]); 4] = [
    (
        Intent::Stop,
        [
            &["ferma", "basta"],
            &["stop", "halt"],
            &["arrête", "stop"],
            &["para", "detente"],
        ],
    ),
    (
        Intent::Confirm,
        [
            &["conferma", "procedi"],
            &["confirm", "proceed"],
            &["confirme", "procède"],
            &["confirma", "procede"],
        ],
    ),
    (
        Intent::Cancel,
        [&["annulla"], &["cancel"], &["annule"], &["cancela"]],
    ),
    (
        Intent::NewProject,
        [
            &["nuovo progetto"],
            &["new project"],
            &["nouveau projet"],
            &["nuevo proyecto"],
        ],
    ),
];

const fn column(lang: Language) -> usize {
    match lang {
        Language::It => 0,
        Language::En => 1,
        Language::Fr => 2,
        Language::Es => 3,
    }
}

pub fn sanitize_transcript(raw: &str) -> SolarResult<String> {
    let clean: String = raw
        .chars()
        .filter(|c| !c.is_control() || *c == ' ')
        .filter(|c| !matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}'))
        .collect();
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        return Err(SolarError::invalid("solar.error.voice.empty"));
    }
    if trimmed.chars().count() > MAX_TRANSCRIPT_CHARS {
        return Err(SolarError::limit("solar.error.voice.too_long"));
    }
    Ok(trimmed.to_owned())
}

#[must_use]
pub fn parse_intent(transcript: &str, lang: Language) -> Intent {
    let text = transcript.to_lowercase();
    let words: Vec<&str> = text.split_whitespace().collect();
    let joined = words.join(" ");
    TABLE
        .iter()
        .find(|(_, columns)| {
            columns
                .get(column(lang))
                .is_some_and(|phrases| phrases.iter().any(|p| joined == *p))
        })
        .map_or(Intent::Unknown, |(intent, _)| *intent)
}
