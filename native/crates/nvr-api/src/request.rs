use nuxiva_nvr_core::valid_id;

pub const MAX_WINDOW_MS: u64 = 7 * 86_400_000;
pub const MAX_LIMIT: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestError {
    Camera,
    Range,
    TooLarge,
    Limit,
}

impl RequestError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Camera => "nvr.camera.unknown",
            Self::Range => "nvr.range.invalid",
            Self::TooLarge => "nvr.range.too_large",
            Self::Limit => "nvr.limit.invalid",
        }
    }
}

pub fn validate_range(
    camera: &str,
    from_ms: u64,
    to_ms: u64,
    limit: usize,
) -> Result<(), RequestError> {
    if !valid_id(camera) {
        return Err(RequestError::Camera);
    }
    if to_ms <= from_ms {
        return Err(RequestError::Range);
    }
    if to_ms.saturating_sub(from_ms) > MAX_WINDOW_MS {
        return Err(RequestError::TooLarge);
    }
    if limit == 0 || limit > MAX_LIMIT {
        return Err(RequestError::Limit);
    }
    Ok(())
}
