use serde::{Deserialize, Serialize};

pub const MAX_PIXELS: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Color {
    Black,
    White,
    Gray,
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Blue,
    Purple,
    Pink,
    Brown,
}

const COUNT: usize = 12;
const ALL: [Color; COUNT] = [
    Color::Black,
    Color::White,
    Color::Gray,
    Color::Red,
    Color::Orange,
    Color::Yellow,
    Color::Green,
    Color::Cyan,
    Color::Blue,
    Color::Purple,
    Color::Pink,
    Color::Brown,
];

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < f32::EPSILON
}

fn hsv(red: u8, green: u8, blue: u8) -> (f32, f32, f32) {
    let (r, g, b) = (
        f32::from(red) / 255.0,
        f32::from(green) / 255.0,
        f32::from(blue) / 255.0,
    );
    let max = r.max(g).max(b);
    let delta = max - r.min(g).min(b);
    let hue = if delta < f32::EPSILON {
        0.0
    } else if near(max, r) {
        60.0 * ((g - b) / delta).rem_euclid(6.0)
    } else if near(max, g) {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    let sat = if max < f32::EPSILON { 0.0 } else { delta / max };
    (hue, sat, max)
}

#[must_use]
pub fn name(red: u8, green: u8, blue: u8) -> Color {
    let (hue, sat, val) = hsv(red, green, blue);
    if val < 0.18 {
        return Color::Black;
    }
    if sat < 0.12 {
        return if val > 0.82 {
            Color::White
        } else if val < 0.3 {
            Color::Black
        } else {
            Color::Gray
        };
    }
    if sat < 0.2 && val > 0.9 {
        return Color::White;
    }
    match hue {
        x if !(15.0..345.0).contains(&x) => Color::Red,
        x if x < 40.0 => {
            if val < 0.6 {
                Color::Brown
            } else {
                Color::Orange
            }
        }
        x if x < 70.0 => Color::Yellow,
        x if x < 165.0 => Color::Green,
        x if x < 200.0 => Color::Cyan,
        x if x < 260.0 => Color::Blue,
        x if x < 300.0 => Color::Purple,
        _ => Color::Pink,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Share {
    pub color: Color,
    pub share: f32,
}

#[must_use]
pub fn dominant(pixels: &[[u8; 3]], top: usize) -> Vec<Share> {
    if pixels.is_empty() || pixels.len() > MAX_PIXELS {
        return Vec::new();
    }
    let mut counts = [0u32; COUNT];
    for [r, g, b] in pixels {
        let index = ALL.iter().position(|c| *c == name(*r, *g, *b)).unwrap_or(0);
        if let Some(slot) = counts.get_mut(index) {
            *slot = slot.saturating_add(1);
        }
    }
    let total = f32::from(u16::try_from(pixels.len()).unwrap_or(u16::MAX));
    let mut shares: Vec<Share> = ALL
        .iter()
        .zip(counts)
        .filter(|(_, n)| *n > 0)
        .map(|(c, n)| Share {
            color: *c,
            share: f32::from(u16::try_from(n).unwrap_or(u16::MAX)) / total,
        })
        .collect();
    shares.sort_by(|a, b| b.share.total_cmp(&a.share).then(a.color.cmp(&b.color)));
    shares.truncate(top.min(3));
    shares
}
