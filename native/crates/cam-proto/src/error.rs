use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CamError {
    NetDenied,
    NetUnreachable,
    Timeout,
    AuthFailed,
    AuthLocked,
    NotOnvif,
    NoStream,
    BadResponse,
    TooLarge,
    InvalidInput,
    Cancelled,
}

pub type CamResult<T> = Result<T, CamError>;

impl CamError {
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::NetDenied => "cam.net.denied",
            Self::NetUnreachable => "cam.net.unreachable",
            Self::Timeout => "cam.net.timeout",
            Self::AuthFailed => "cam.auth.failed",
            Self::AuthLocked => "cam.auth.locked",
            Self::NotOnvif => "cam.onvif.absent",
            Self::NoStream => "cam.stream.none",
            Self::BadResponse => "cam.response.invalid",
            Self::TooLarge => "cam.response.too_large",
            Self::InvalidInput => "cam.input.invalid",
            Self::Cancelled => "cam.cancelled",
        }
    }
}

impl fmt::Display for CamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for CamError {}
