#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceError {
    Platform,
}

impl SurfaceError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Platform => "surface.error.platform",
        }
    }
}
