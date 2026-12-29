use slint::{Color, ComponentHandle};
use solar_design::{Rgb, Theme};

use crate::{AppWindow, Tokens};

#[must_use]
pub const fn to_color(rgb: Rgb) -> Color {
    Color::from_rgb_u8(rgb.0, rgb.1, rgb.2)
}

pub fn apply_theme(window: &AppWindow, theme: &Theme) {
    let tokens = window.global::<Tokens>();
    let p = &theme.palette;
    tokens.set_background(to_color(p.background));
    tokens.set_surface(to_color(p.surface));
    tokens.set_text(to_color(p.text));
    tokens.set_muted(to_color(p.muted));
    tokens.set_accent(to_color(p.accent));
    tokens.set_on_accent(to_color(p.on_accent));
    tokens.set_danger(to_color(p.danger));
}
