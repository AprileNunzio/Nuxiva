use serde::{Deserialize, Serialize};

#[must_use]
pub fn unit(value: f32) -> bool {
    value.is_finite() && (0.0..=1.0).contains(&value)
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    #[must_use]
    pub fn valid(self) -> bool {
        unit(self.x) && unit(self.y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    #[must_use]
    pub fn valid(self) -> bool {
        [self.x, self.y, self.w, self.h].into_iter().all(unit)
            && self.w > 0.0
            && self.h > 0.0
            && self.x + self.w <= 1.0 + f32::EPSILON
            && self.y + self.h <= 1.0 + f32::EPSILON
    }

    #[must_use]
    pub fn center(self) -> Point {
        Point {
            x: self.x + self.w / 2.0,
            y: self.y + self.h / 2.0,
        }
    }

    #[must_use]
    pub fn corners(self) -> [Point; 4] {
        [
            Point {
                x: self.x,
                y: self.y,
            },
            Point {
                x: self.x + self.w,
                y: self.y,
            },
            Point {
                x: self.x,
                y: self.y + self.h,
            },
            Point {
                x: self.x + self.w,
                y: self.y + self.h,
            },
        ]
    }
}
