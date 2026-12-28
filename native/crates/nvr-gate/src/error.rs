#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateError {
    Dimensions,
    Roi,
    Frame,
}

impl GateError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Dimensions => "nvr.gate.dimensions",
            Self::Roi => "nvr.gate.roi",
            Self::Frame => "nvr.gate.frame",
        }
    }
}

pub type GateResult<T> = Result<T, GateError>;
