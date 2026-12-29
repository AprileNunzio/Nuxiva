use solar_domain::{SolarError, SolarResult};

pub const DEFAULT_DATA_DIR: &str = "Nuxiva";
const MAX_PATH_CHARS: usize = 240;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataRoot {
    DocumentsDefault,
    Custom(String),
}

fn hostile(c: char) -> bool {
    c.is_control()
        || matches!(c, '<' | '>' | '"' | '|' | '?' | '*')
        || matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
}

fn absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    let drive = bytes.first().is_some_and(u8::is_ascii_alphabetic)
        && bytes.get(1) == Some(&b':')
        && matches!(bytes.get(2), Some(b'\\' | b'/'));
    drive || path.starts_with('/') || path.starts_with("\\\\")
}

impl DataRoot {
    pub fn custom(raw: &str) -> SolarResult<Self> {
        let text = raw.trim();
        if text.is_empty() {
            return Err(SolarError::invalid("solar.error.storage.empty"));
        }
        if text.chars().count() > MAX_PATH_CHARS {
            return Err(SolarError::limit("solar.error.storage.too_long"));
        }
        if text.chars().any(hostile) {
            return Err(SolarError::invalid("solar.error.storage.forbidden_char"));
        }
        if !absolute(text) {
            return Err(SolarError::invalid("solar.error.storage.not_absolute"));
        }
        if text.split(['\\', '/']).any(|part| part == "..") {
            return Err(SolarError::denied("solar.error.storage.traversal"));
        }
        Ok(Self::Custom(text.to_owned()))
    }

    #[must_use]
    pub fn resolve(&self, documents: &str) -> String {
        match self {
            Self::DocumentsDefault => {
                let base = documents.trim_end_matches(['\\', '/']);
                format!("{base}/{DEFAULT_DATA_DIR}")
            }
            Self::Custom(path) => path.clone(),
        }
    }
}
