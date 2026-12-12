use std::fmt::Write;

use crate::geometry::Rect;

pub const MAX_MASKS: usize = 16;

#[must_use]
pub fn valid_masks(masks: &[Rect]) -> bool {
    masks.len() <= MAX_MASKS && masks.iter().all(|m| m.valid())
}

#[must_use]
pub fn mask_filter(masks: &[Rect]) -> Option<String> {
    if masks.is_empty() || !valid_masks(masks) {
        return None;
    }
    let mut out = String::new();
    for (i, m) in masks.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let written = write!(
            out,
            "drawbox=x=iw*{:.4}:y=ih*{:.4}:w=iw*{:.4}:h=ih*{:.4}:color=black:t=fill",
            m.x, m.y, m.w, m.h
        );
        if written.is_err() {
            return None;
        }
    }
    Some(out)
}
