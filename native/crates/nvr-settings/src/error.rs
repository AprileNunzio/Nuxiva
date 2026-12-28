use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsError {
    Invalid,
    Version,
    Crypto,
    TooLarge,
}

impl SettingsError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Invalid => "nvr.settings.invalid",
            Self::Version => "nvr.settings.version",
            Self::Crypto => "nvr.settings.crypto",
            Self::TooLarge => "nvr.settings.too_large",
        }
    }
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for SettingsError {}

pub type SettingsResult<T> = Result<T, SettingsError>;
