use serde::Serialize;

use crate::contrast::{Rgb, contrast_ratio};
use crate::layout::Spacing;
use crate::motion::{Motion, MotionPreference};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeKind {
    Light,
    Dark,
    HighContrast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Palette {
    pub background: Rgb,
    pub surface: Rgb,
    pub text: Rgb,
    pub muted: Rgb,
    pub accent: Rgb,
    pub on_accent: Rgb,
    pub danger: Rgb,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Theme {
    pub kind: ThemeKind,
    pub palette: Palette,
    pub spacing: Spacing,
    pub motion: Motion,
}

impl Theme {
    #[must_use]
    pub const fn new(kind: ThemeKind, motion: MotionPreference) -> Self {
        let palette = match kind {
            ThemeKind::Light => Palette {
                background: Rgb(246, 247, 251),
                surface: Rgb(255, 255, 255),
                text: Rgb(18, 22, 33),
                muted: Rgb(84, 91, 110),
                accent: Rgb(52, 70, 214),
                on_accent: Rgb(255, 255, 255),
                danger: Rgb(176, 32, 52),
            },
            ThemeKind::Dark => Palette {
                background: Rgb(12, 14, 22),
                surface: Rgb(24, 28, 42),
                text: Rgb(236, 239, 248),
                muted: Rgb(166, 173, 194),
                accent: Rgb(140, 158, 255),
                on_accent: Rgb(10, 12, 24),
                danger: Rgb(255, 128, 140),
            },
            ThemeKind::HighContrast => Palette {
                background: Rgb(0, 0, 0),
                surface: Rgb(0, 0, 0),
                text: Rgb(255, 255, 255),
                muted: Rgb(224, 224, 224),
                accent: Rgb(255, 235, 59),
                on_accent: Rgb(0, 0, 0),
                danger: Rgb(255, 138, 128),
            },
        };
        Self {
            kind,
            palette,
            spacing: Spacing::standard(),
            motion: Motion::for_preference(motion),
        }
    }

    #[must_use]
    pub fn accessible(&self) -> bool {
        let p = &self.palette;
        [
            (p.text, p.background),
            (p.text, p.surface),
            (p.muted, p.surface),
            (p.on_accent, p.accent),
            (p.danger, p.surface),
        ]
        .iter()
        .all(|(fg, bg)| contrast_ratio(*fg, *bg) >= 4.5)
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}
