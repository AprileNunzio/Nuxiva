use serde::{Deserialize, Serialize};

use crate::geometry::{Point, Rect};

pub const MIN_VERTICES: usize = 3;
pub const MAX_VERTICES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Center,
    Any,
    Full,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Polygon {
    pub points: Vec<Point>,
}

impl Polygon {
    #[must_use]
    pub fn valid(&self) -> bool {
        (MIN_VERTICES..=MAX_VERTICES).contains(&self.points.len())
            && self.points.iter().all(|p| p.valid())
    }

    #[must_use]
    pub fn contains(&self, p: Point) -> bool {
        let mut inside = false;
        for (a, b) in self.points.iter().zip(self.points.iter().cycle().skip(1)) {
            let crosses = (a.y > p.y) != (b.y > p.y);
            if crosses && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                inside = !inside;
            }
        }
        inside
    }

    #[must_use]
    pub fn hits(&self, rect: Rect, mode: Mode) -> bool {
        match mode {
            Mode::Center => self.contains(rect.center()),
            Mode::Any => {
                rect.corners().into_iter().any(|c| self.contains(c)) || self.contains(rect.center())
            }
            Mode::Full => rect.corners().into_iter().all(|c| self.contains(c)),
        }
    }
}
