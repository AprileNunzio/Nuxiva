#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxError {
    Hub,
    User,
    Path,
    Capability,
    Hardening,
}

impl LinuxError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Hub => "nodelinux.error.hub",
            Self::User => "nodelinux.error.user",
            Self::Path => "nodelinux.error.path",
            Self::Capability => "nodelinux.error.capability",
            Self::Hardening => "nodelinux.error.hardening",
        }
    }
}

pub type LinuxResult<T> = Result<T, LinuxError>;
