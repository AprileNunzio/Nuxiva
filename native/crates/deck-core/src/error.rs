use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeckError {
    InputTooLarge,
    InvalidConfig,
    InvalidRequest,
    TooManySurfaces,
}

impl DeckError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::InputTooLarge => "deck.input_too_large",
            Self::InvalidConfig => "deck.invalid_config",
            Self::InvalidRequest => "deck.invalid_request",
            Self::TooManySurfaces => "deck.too_many_surfaces",
        }
    }
}

impl fmt::Display for DeckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for DeckError {}

pub type DeckResult<T> = Result<T, DeckError>;
