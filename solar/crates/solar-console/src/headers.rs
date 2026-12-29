pub const SECURITY_HEADERS: [(&str, &str); 7] = [
    (
        "Strict-Transport-Security",
        "max-age=63072000; includeSubDomains",
    ),
    (
        "Content-Security-Policy",
        "default-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
    ),
    ("X-Content-Type-Options", "nosniff"),
    ("X-Frame-Options", "DENY"),
    ("Referrer-Policy", "no-referrer"),
    ("Cross-Origin-Opener-Policy", "same-origin"),
    ("Cache-Control", "no-store"),
];

#[must_use]
pub fn origin_allowed(origin: &str, allowed: &[&str]) -> bool {
    !origin.is_empty() && origin != "null" && allowed.contains(&origin)
}
