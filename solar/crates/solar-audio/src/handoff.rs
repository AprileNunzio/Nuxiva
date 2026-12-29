use solar_domain::{SolarError, SolarResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    pub t_ms: u64,
    pub seq: u64,
}

pub const MAX_GAP_MS: u64 = 40;

pub fn merge(old: &[Frame], new: &[Frame]) -> SolarResult<Vec<Frame>> {
    let Some(first_new) = new.first() else {
        return Ok(old.to_vec());
    };
    let mut out: Vec<Frame> = old
        .iter()
        .copied()
        .filter(|f| f.t_ms < first_new.t_ms)
        .collect();
    out.extend_from_slice(new);
    for pair in out.windows(2) {
        if let [a, b] = pair {
            if b.t_ms < a.t_ms {
                return Err(SolarError::integrity("solar.error.audio.order"));
            }
            if b.t_ms.saturating_sub(a.t_ms) > MAX_GAP_MS {
                return Err(SolarError::integrity("solar.error.audio.gap"));
            }
        }
    }
    Ok(out)
}

#[derive(Debug)]
pub struct PreRoll {
    frames: std::collections::VecDeque<Frame>,
    capacity: usize,
}

impl PreRoll {
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            frames: std::collections::VecDeque::with_capacity(capacity),
            capacity: capacity.max(1),
        }
    }

    pub fn push(&mut self, frame: Frame) {
        if self.frames.len() >= self.capacity {
            self.frames.pop_front();
        }
        self.frames.push_back(frame);
    }

    #[must_use]
    pub fn snapshot(&self) -> Vec<Frame> {
        self.frames.iter().copied().collect()
    }
}
