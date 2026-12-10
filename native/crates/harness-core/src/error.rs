use std::fmt;

use crate::component::Component;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HarnessError {
    InvalidName,
    EmptyContent,
    TooLarge(&'static str),
    TooMany(&'static str),
    Forbidden(&'static str),
    Locked(Component),
    MissingEntry,
    Executor(String),
    Proposer(String),
    Budget,
    InvalidBudget,
    Parse,
    Store(String),
}

pub type HarnessResult<T> = Result<T, HarnessError>;

impl fmt::Display for HarnessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidName => f.write_str("invalid entry name"),
            Self::EmptyContent => f.write_str("empty content"),
            Self::TooLarge(what) => write!(f, "{what} exceeds its size limit"),
            Self::TooMany(what) => write!(f, "too many {what}"),
            Self::Forbidden(why) => write!(f, "forbidden content: {why}"),
            Self::Locked(component) => {
                write!(
                    f,
                    "component {} requires human approval",
                    component.as_str()
                )
            }
            Self::MissingEntry => f.write_str("entry does not exist"),
            Self::Executor(msg) => write!(f, "executor failed: {msg}"),
            Self::Proposer(msg) => write!(f, "proposer failed: {msg}"),
            Self::Budget => f.write_str("execution budget exhausted"),
            Self::InvalidBudget => f.write_str("invalid recursion budget"),
            Self::Parse => f.write_str("malformed document"),
            Self::Store(msg) => write!(f, "knowledge store failed: {msg}"),
        }
    }
}

impl std::error::Error for HarnessError {}
