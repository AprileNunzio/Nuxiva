use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrateError {
    InvalidId,
    TooManyCameras,
    InvalidSheet,
}

impl CalibrateError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidId => "nvr.calibrate.invalid_id",
            Self::TooManyCameras => "nvr.calibrate.too_many_cameras",
            Self::InvalidSheet => "nvr.calibrate.invalid_sheet",
        }
    }
}

impl fmt::Display for CalibrateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for CalibrateError {}

pub type CalibrateResult<T> = Result<T, CalibrateError>;
