pub const LOCALES: [&str; 4] = ["it", "en", "fr", "es"];

#[must_use]
pub fn pick_locale(tag: &str) -> &'static str {
    let primary = tag
        .split(['-', '_', '.'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    LOCALES
        .iter()
        .copied()
        .find(|l| *l == primary)
        .unwrap_or("en")
}
