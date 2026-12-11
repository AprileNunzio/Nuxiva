use serde::{Deserialize, Serialize};

pub const DECAY: f64 = -0.5;
pub const FACTOR: f64 = 19.0 / 81.0;
pub const MAX_INTERVAL_DAYS: u32 = 36_500;

pub const DEFAULT_W: [f64; 19] = [
    0.40255, 1.18385, 3.173, 15.69105, 7.1949, 0.5345, 1.4604, 0.0046, 1.54575, 0.1192, 1.01925,
    1.9395, 0.11, 0.29605, 2.2698, 0.2315, 2.9898, 0.51655, 0.6621,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rating {
    Again,
    Hard,
    Good,
    Easy,
}

impl Rating {
    #[must_use]
    pub const fn grade(self) -> f64 {
        match self {
            Self::Again => 1.0,
            Self::Hard => 2.0,
            Self::Good => 3.0,
            Self::Easy => 4.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Memory {
    pub stability: f64,
    pub difficulty: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fsrs {
    w: [f64; 19],
}

impl Default for Fsrs {
    fn default() -> Self {
        Self { w: DEFAULT_W }
    }
}

#[must_use]
pub fn retrievability(elapsed_days: f64, stability: f64) -> f64 {
    if stability <= 0.0 {
        return 0.0;
    }
    (1.0 + FACTOR * elapsed_days.max(0.0) / stability).powf(DECAY)
}

#[must_use]
pub fn interval(stability: f64, retention: f64) -> u32 {
    let retention = retention.clamp(0.7, 0.97);
    let days = (stability / FACTOR * (retention.powf(1.0 / DECAY) - 1.0)).round();
    if days.is_nan() || days < 1.0 {
        return 1;
    }
    if days >= f64::from(MAX_INTERVAL_DAYS) {
        return MAX_INTERVAL_DAYS;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = days as u32;
    whole
}

impl Fsrs {
    fn w(&self, index: usize) -> f64 {
        self.w.get(index).copied().unwrap_or(0.0)
    }

    fn initial_difficulty(&self, rating: Rating) -> f64 {
        (self.w(4) - (self.w(5) * (rating.grade() - 1.0)).exp() + 1.0).clamp(1.0, 10.0)
    }

    #[must_use]
    pub fn first(&self, rating: Rating) -> Memory {
        let index = match rating {
            Rating::Again => 0,
            Rating::Hard => 1,
            Rating::Good => 2,
            Rating::Easy => 3,
        };
        Memory {
            stability: self.w(index).max(0.01),
            difficulty: self.initial_difficulty(rating),
        }
    }

    fn next_difficulty(&self, difficulty: f64, rating: Rating) -> f64 {
        let delta = -self.w(6) * (rating.grade() - 3.0);
        let damped = difficulty + delta * (10.0 - difficulty) / 9.0;
        let reverted =
            self.w(7) * self.initial_difficulty(Rating::Easy) + (1.0 - self.w(7)) * damped;
        reverted.clamp(1.0, 10.0)
    }

    fn success_stability(&self, memory: Memory, r: f64, rating: Rating) -> f64 {
        let hard = if rating == Rating::Hard {
            self.w(15)
        } else {
            1.0
        };
        let easy = if rating == Rating::Easy {
            self.w(16)
        } else {
            1.0
        };
        let growth = self.w(8).exp()
            * (11.0 - memory.difficulty)
            * memory.stability.powf(-self.w(9))
            * ((self.w(10) * (1.0 - r)).exp() - 1.0)
            * hard
            * easy;
        memory.stability * (1.0 + growth)
    }

    fn lapse_stability(&self, memory: Memory, r: f64) -> f64 {
        let forgot = self.w(11)
            * memory.difficulty.powf(-self.w(12))
            * ((memory.stability + 1.0).powf(self.w(13)) - 1.0)
            * (self.w(14) * (1.0 - r)).exp();
        forgot.min(memory.stability)
    }

    fn same_day_stability(&self, memory: Memory, rating: Rating) -> f64 {
        memory.stability * (self.w(17) * (rating.grade() - 3.0 + self.w(18))).exp()
    }

    #[must_use]
    pub fn next(&self, memory: Memory, elapsed_days: f64, rating: Rating) -> Memory {
        let r = retrievability(elapsed_days, memory.stability);
        let stability = if elapsed_days < 1.0 {
            self.same_day_stability(memory, rating)
        } else if rating == Rating::Again {
            self.lapse_stability(memory, r)
        } else {
            self.success_stability(memory, r, rating)
        };
        Memory {
            stability: stability.clamp(0.01, f64::from(MAX_INTERVAL_DAYS)),
            difficulty: self.next_difficulty(memory.difficulty, rating),
        }
    }
}
