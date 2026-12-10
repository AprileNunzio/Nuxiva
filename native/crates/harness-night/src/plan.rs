use harness_core::{Budget, HarnessError, HarnessResult, Mode, name_ok};

pub const MINUTES_PER_DAY: u16 = 1440;
pub const MAX_TASKS: usize = 64;
pub const MAX_TASK_TEXT: usize = 16 * 1024;
pub const MAX_NIGHT_EXECUTIONS: u32 = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    start: u16,
    end: u16,
}

impl Window {
    pub fn new(start_minute: u16, end_minute: u16) -> HarnessResult<Self> {
        if start_minute >= MINUTES_PER_DAY
            || end_minute >= MINUTES_PER_DAY
            || start_minute == end_minute
        {
            return Err(HarnessError::InvalidBudget);
        }
        Ok(Self {
            start: start_minute,
            end: end_minute,
        })
    }

    #[must_use]
    pub fn contains(&self, minute: u16) -> bool {
        if minute >= MINUTES_PER_DAY {
            return false;
        }
        if self.start < self.end {
            minute >= self.start && minute < self.end
        } else {
            minute >= self.start || minute < self.end
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub domain: String,
    pub text: String,
}

impl Task {
    pub fn new(domain: &str, text: &str) -> HarnessResult<Self> {
        if !name_ok(domain) || domain.starts_with(['_', '-']) {
            return Err(HarnessError::InvalidName);
        }
        if text.trim().is_empty() {
            return Err(HarnessError::EmptyContent);
        }
        if text.len() > MAX_TASK_TEXT {
            return Err(HarnessError::TooLarge("task"));
        }
        Ok(Self {
            domain: domain.to_owned(),
            text: text.to_owned(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub window: Window,
    pub mode: Mode,
    pub budget: Budget,
    pub max_tasks: usize,
    pub night_executions: u32,
}

impl Plan {
    pub fn new(
        window: Window,
        mode: Mode,
        budget: Budget,
        max_tasks: usize,
        night_executions: u32,
    ) -> HarnessResult<Self> {
        if max_tasks == 0
            || max_tasks > MAX_TASKS
            || night_executions == 0
            || night_executions > MAX_NIGHT_EXECUTIONS
        {
            return Err(HarnessError::InvalidBudget);
        }
        Ok(Self {
            window,
            mode,
            budget,
            max_tasks,
            night_executions,
        })
    }
}
