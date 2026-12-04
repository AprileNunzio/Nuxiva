use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngError {
    TooLarge,
    BadJson,
    BadKind,
    BadField(&'static str),
    UnknownItem(&'static str),
}

impl EngError {
    #[must_use]
    pub fn code(self) -> String {
        match self {
            Self::TooLarge => "eng_too_large".to_owned(),
            Self::BadJson => "eng_bad_json".to_owned(),
            Self::BadKind => "eng_bad_kind".to_owned(),
            Self::BadField(name) => format!("eng_bad_{name}"),
            Self::UnknownItem(name) => format!("eng_unknown_{name}"),
        }
    }
}

impl fmt::Display for EngError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.code())
    }
}

impl std::error::Error for EngError {}

pub type EngResult<T> = Result<T, EngError>;
