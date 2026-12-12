use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleError {
    Id,
    Name,
    Limits,
    Confidence,
    Window,
    Action,
    Duplicate,
}

impl RuleError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Id => "rule.id.invalid",
            Self::Name => "rule.name.invalid",
            Self::Limits => "rule.limits.exceeded",
            Self::Confidence => "rule.confidence.invalid",
            Self::Window => "rule.window.invalid",
            Self::Action => "rule.action.invalid",
            Self::Duplicate => "rule.id.duplicate",
        }
    }
}

impl fmt::Display for RuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for RuleError {}
