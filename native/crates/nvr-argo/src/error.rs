use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgoError {
    Io,
    Config,
    Crypto,
    Settings,
    Frame,
    Random,
}

impl ArgoError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Io => "nvr.argo.io",
            Self::Config => "nvr.argo.config",
            Self::Crypto => "nvr.argo.crypto",
            Self::Settings => "nvr.argo.settings",
            Self::Frame => "nvr.argo.frame",
            Self::Random => "nvr.argo.random",
        }
    }
}

impl fmt::Display for ArgoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for ArgoError {}

pub type ArgoResult<T> = Result<T, ArgoError>;
