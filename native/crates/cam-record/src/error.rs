use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordError {
    Camera,
    Uri,
    Root,
    Segment,
    Io,
    Path,
    Key,
    Seal,
}

impl RecordError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Camera => "record.camera.invalid",
            Self::Uri => "record.uri.invalid",
            Self::Root => "record.root.invalid",
            Self::Segment => "record.segment.invalid",
            Self::Io => "record.io.failed",
            Self::Path => "record.path.denied",
            Self::Key => "record.key.invalid",
            Self::Seal => "record.seal.failed",
        }
    }
}

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for RecordError {}
