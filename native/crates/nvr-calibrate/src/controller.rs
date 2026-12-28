use serde::{Deserialize, Serialize};

const HIGH_QUEUE: u32 = 8;
const LOW_QUEUE: u32 = 1;
const HIGH_LATENCY_MS: u32 = 2_000;
const CALM_TICKS: u32 = 30;
const HOT_TICKS: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Load {
    pub queue_depth: u32,
    pub latency_ms: u32,
    pub dropped: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Down,
    Hold,
    Up,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Controller {
    hot: u32,
    calm: u32,
}

impl Controller {
    #[must_use]
    pub const fn new() -> Self {
        Self { hot: 0, calm: 0 }
    }

    pub fn observe(&mut self, load: Load) -> Step {
        let overloaded = load.queue_depth >= HIGH_QUEUE
            || load.latency_ms >= HIGH_LATENCY_MS
            || load.dropped > 0;
        let idle = load.queue_depth <= LOW_QUEUE && load.latency_ms < HIGH_LATENCY_MS / 2;
        if overloaded {
            self.calm = 0;
            self.hot = self.hot.saturating_add(1);
            if self.hot >= HOT_TICKS {
                self.hot = 0;
                return Step::Down;
            }
            return Step::Hold;
        }
        self.hot = 0;
        if idle {
            self.calm = self.calm.saturating_add(1);
            if self.calm >= CALM_TICKS {
                self.calm = 0;
                return Step::Up;
            }
        } else {
            self.calm = 0;
        }
        Step::Hold
    }
}
