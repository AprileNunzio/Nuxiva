use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitError {
    InputTooLarge,
    InvalidKey,
    InvalidLanguage,
    InvalidConfig,
    InvalidState,
    InvalidProposal,
    TooManyTasks,
    Ungrounded,
    Overlapping,
    LowCoverage,
    Cycle,
}

impl SplitError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::InputTooLarge => "multitask.input_too_large",
            Self::InvalidKey => "multitask.invalid_key",
            Self::InvalidLanguage => "multitask.invalid_language",
            Self::InvalidConfig => "multitask.invalid_config",
            Self::InvalidState => "multitask.invalid_state",
            Self::InvalidProposal => "multitask.invalid_proposal",
            Self::TooManyTasks => "multitask.too_many_tasks",
            Self::Ungrounded => "multitask.ungrounded",
            Self::Overlapping => "multitask.overlapping",
            Self::LowCoverage => "multitask.low_coverage",
            Self::Cycle => "multitask.cycle",
        }
    }
}

impl fmt::Display for SplitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for SplitError {}

pub type SplitResult<T> = Result<T, SplitError>;
