use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Invalid,
    NotFound,
    Conflict,
    Denied,
    Integrity,
    Io,
    Crypto,
    Limit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolarError {
    kind: ErrorKind,
    key: &'static str,
    detail: Option<String>,
}

pub type SolarResult<T> = Result<T, SolarError>;

impl SolarError {
    #[must_use]
    pub const fn new(kind: ErrorKind, key: &'static str) -> Self {
        Self {
            kind,
            key,
            detail: None,
        }
    }

    #[must_use]
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    #[must_use]
    pub const fn invalid(key: &'static str) -> Self {
        Self::new(ErrorKind::Invalid, key)
    }

    #[must_use]
    pub const fn limit(key: &'static str) -> Self {
        Self::new(ErrorKind::Limit, key)
    }

    #[must_use]
    pub const fn denied(key: &'static str) -> Self {
        Self::new(ErrorKind::Denied, key)
    }

    #[must_use]
    pub const fn integrity(key: &'static str) -> Self {
        Self::new(ErrorKind::Integrity, key)
    }

    #[must_use]
    pub const fn crypto(key: &'static str) -> Self {
        Self::new(ErrorKind::Crypto, key)
    }

    #[must_use]
    pub const fn not_found(key: &'static str) -> Self {
        Self::new(ErrorKind::NotFound, key)
    }

    #[must_use]
    pub const fn conflict(key: &'static str) -> Self {
        Self::new(ErrorKind::Conflict, key)
    }

    #[must_use]
    pub fn io(key: &'static str, source: &std::io::Error) -> Self {
        Self::new(ErrorKind::Io, key).with_detail(source.to_string())
    }

    #[must_use]
    pub const fn kind(&self) -> ErrorKind {
        self.kind
    }

    #[must_use]
    pub const fn key(&self) -> &'static str {
        self.key
    }

    #[must_use]
    pub fn detail(&self) -> Option<&str> {
        self.detail.as_deref()
    }
}

impl fmt::Display for SolarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}:{}", self.kind, self.key)
    }
}

impl std::error::Error for SolarError {}
