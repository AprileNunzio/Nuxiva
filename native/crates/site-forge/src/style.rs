use crate::error::ForgeResult;
use crate::escape;
use crate::spec::{Mode, Theme};

fn channel(hex: &str, from: usize) -> f32 {
    let part = hex.get(from..from.saturating_add(2)).unwrap_or("00");
    let value = f32::from(u8::from_str_radix(part, 16).unwrap_or(0)) / 255.0;
    if value <= 0.039_28 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

#[must_use]
pub fn luminance(color: &str) -> f32 {
    let hex = color.trim_start_matches('#');
    0.2126 * channel(hex, 0) + 0.7152 * channel(hex, 2) + 0.0722 * channel(hex, 4)
}

#[must_use]
pub fn ink(color: &str) -> &'static str {
    let l = luminance(color);
    if (1.05 / (l + 0.05)) >= ((l + 0.05) / 0.05) {
        "#ffffff"
    } else {
        "#0b0f19"
    }
}

pub fn css(theme: &Theme) -> ForgeResult<String> {
    let accent = escape::color(&theme.accent)?;
    let on_accent = ink(&accent);
    let (bg, fg, muted, card, line) = match theme.mode {
        Mode::Light => ("#ffffff", "#111827", "#4b5563", "#f8fafc", "#e5e7eb"),
        Mode::Dark => ("#0b0f19", "#f3f4f6", "#9ca3af", "#111827", "#1f2937"),
    };
    Ok(format!(
        ":root{{--bg:{bg};--fg:{fg};--muted:{muted};--card:{card};--line:{line};--accent:{accent};--on-accent:{on_accent};color-scheme:{scheme}}}
*,*::before,*::after{{box-sizing:border-box}}
html{{-webkit-text-size-adjust:100%;text-size-adjust:100%}}
body{{margin:0;background:var(--bg);color:var(--fg);font:1.0625rem/1.65 system-ui,-apple-system,\"Segoe UI\",Roboto,\"Noto Sans\",sans-serif}}
img{{max-width:100%;height:auto;display:block;border-radius:.75rem}}
a{{color:var(--accent)}}
a:focus-visible,summary:focus-visible{{outline:3px solid var(--accent);outline-offset:3px}}
.skip{{position:absolute;left:-999px}}
.skip:focus{{left:1rem;top:1rem;background:var(--bg);padding:.5rem 1rem;z-index:10}}
header{{display:flex;flex-wrap:wrap;gap:1rem;align-items:center;justify-content:space-between;padding:1rem clamp(1rem,4vw,3rem);border-bottom:1px solid var(--line);position:sticky;top:0;background:var(--bg)}}
.brand{{font-weight:700;font-size:1.2rem;color:var(--fg);text-decoration:none}}
nav ul{{display:flex;flex-wrap:wrap;gap:1.25rem;list-style:none;margin:0;padding:0}}
nav a{{color:var(--muted);text-decoration:none}}
nav a[aria-current=page],nav a:hover{{color:var(--fg)}}
main{{max-width:72rem;margin:0 auto;padding:0 clamp(1rem,4vw,3rem)}}
section{{padding:clamp(2.5rem,6vw,5rem) 0;border-bottom:1px solid var(--line)}}
section:last-child{{border-bottom:0}}
h1{{font-size:clamp(2.2rem,5vw,3.6rem);line-height:1.1;margin:0 0 1rem;letter-spacing:-.02em}}
h2{{font-size:clamp(1.6rem,3vw,2.2rem);margin:0 0 1.5rem}}
h3{{margin:0 0 .5rem}}
.hero p{{font-size:1.25rem;color:var(--muted);max-width:44rem}}
.button{{display:inline-block;margin-top:1rem;padding:.8rem 1.4rem;border-radius:.6rem;background:var(--accent);color:var(--on-accent);text-decoration:none;font-weight:600}}
.grid{{display:grid;gap:1.25rem;grid-template-columns:repeat(auto-fit,minmax(15rem,1fr))}}
.card{{background:var(--card);border:1px solid var(--line);border-radius:1rem;padding:1.5rem}}
.card p{{color:var(--muted);margin:0}}
.price{{font-size:1.8rem;font-weight:700;color:var(--fg)!important}}
figure{{margin:0}}
figcaption{{color:var(--muted);font-size:.9rem;margin-top:.5rem}}
details{{border-bottom:1px solid var(--line);padding:1rem 0}}
summary{{cursor:pointer;font-weight:600}}
blockquote{{margin:0;font-size:1.4rem;border-left:4px solid var(--accent);padding-left:1.5rem}}
cite{{display:block;margin-top:1rem;color:var(--muted);font-size:1rem;font-style:normal}}
address{{font-style:normal}}
footer{{padding:2rem clamp(1rem,4vw,3rem);color:var(--muted);border-top:1px solid var(--line);text-align:center}}
@media (prefers-reduced-motion:reduce){{*{{scroll-behavior:auto!important;transition:none!important}}}}
",
        scheme = if theme.mode == Mode::Dark { "dark" } else { "light" }
    ))
}
