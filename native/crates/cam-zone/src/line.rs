use serde::{Deserialize, Serialize};

use crate::geometry::Point;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    AToB,
    BToA,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub a: Point,
    pub b: Point,
}

fn side(l: Line, p: Point) -> f32 {
    (l.b.x - l.a.x) * (p.y - l.a.y) - (l.b.y - l.a.y) * (p.x - l.a.x)
}

impl Line {
    #[must_use]
    pub fn valid(self) -> bool {
        self.a.valid()
            && self.b.valid()
            && (self.a.x - self.b.x).abs() + (self.a.y - self.b.y).abs() > 0.01
    }

    #[must_use]
    pub fn crossing(self, previous: Point, now: Point) -> Option<Direction> {
        let before = side(self, previous);
        let after = side(self, now);
        if before == 0.0 || after == 0.0 || (before > 0.0) == (after > 0.0) {
            return None;
        }
        let (p, q) = (
            side(
                Line {
                    a: previous,
                    b: now,
                },
                self.a,
            ),
            side(
                Line {
                    a: previous,
                    b: now,
                },
                self.b,
            ),
        );
        if p == 0.0 || q == 0.0 || (p > 0.0) == (q > 0.0) {
            return None;
        }
        Some(if before > 0.0 {
            Direction::AToB
        } else {
            Direction::BToA
        })
    }
}
