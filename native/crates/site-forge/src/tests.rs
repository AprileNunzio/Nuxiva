use std::path::Path;

use serde_json::json;

use crate::escape;
use crate::{CSP, ForgeError, Site, build, ink, write};

fn sample() -> serde_json::Value {
    json!({
        "title": "Forno Aurora",
        "lang": "it",
        "description": "Pane a lievitazione naturale",
        "base_url": "https://forno.example",
        "theme": {"accent": "#B45309", "mode": "light"},
        "pages": [
            {"slug": "index", "title": "Home", "blocks": [
                {"kind": "hero", "heading": "Pane vero", "text": "Ogni mattina", "action": {"label": "Contatti", "href": "contatti.html"}},
                {"kind": "features", "heading": "Perché noi", "items": [{"title": "Lievito madre", "text": "48 ore"}]},
                {"kind": "gallery", "images": [{"src": "assets/pane-1.webp", "alt": "Pagnotta"}]},
                {"kind": "pricing", "plans": [{"name": "Base", "price": "5 €", "features": ["1 kg"]}]},
                {"kind": "faq", "items": [{"title": "Consegnate?", "text": "Sì"}]},
                {"kind": "quote", "text": "Il migliore", "author": "Anna"}
            ]},
            {"slug": "contatti", "title": "Contatti", "blocks": [
                {"kind": "contact", "email": "ciao@forno.example", "phone": "+39 02 1234 5678", "address": "Via Roma 1"}
            ]}
        ]
    })
}

fn parse(value: &serde_json::Value) -> Result<Site, ForgeError> {
    Site::parse(&value.to_string())
}

#[test]
fn a_full_site_builds_every_file() {
    let site = parse(&sample()).expect("valid");
    let files = build(&site).expect("build");
    let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "index.html",
            "contatti.html",
            "style.css",
            "robots.txt",
            "sitemap.xml"
        ]
    );
    let index = &files[0].1;
    assert!(index.starts_with("<!DOCTYPE html><html lang=\"it\">"));
    assert!(index.contains(CSP));
    assert!(index.contains("<a class=\"button\" href=\"contatti.html\">Contatti</a>"));
    assert!(index.contains("aria-current=\"page\""));
    assert!(!index.contains("<script"));
    assert!(files[1].1.contains("href=\"tel:+390212345678\""));
    assert!(
        files[4]
            .1
            .contains("<loc>https://forno.example/contatti.html</loc>")
    );
}

#[test]
fn text_is_always_escaped() {
    let mut value = sample();
    value["title"] = json!("<script>alert(1)</script>");
    value["pages"][0]["blocks"][0]["heading"] = json!("\"><img src=x onerror=alert(1)>");
    let site = parse(&value).expect("valid");
    let files = build(&site).expect("build");
    let index = &files[0].1;
    assert!(!index.contains("<script>"));
    assert!(!index.contains("<img src=x"));
    assert!(index.contains("&lt;script&gt;"));
    assert!(index.contains("&quot;&gt;&lt;img"));
}

#[test]
fn dangerous_links_are_refused() {
    for href in [
        "javascript:alert(1)",
        "data:text/html,x",
        "http://plain.example",
        "//evil.example",
        "https://u@evil.example",
        "missing.html",
        "#Bad Anchor",
        "vbscript:x",
        "https://a.example/\"x",
    ] {
        let mut value = sample();
        value["pages"][0]["blocks"][0]["action"]["href"] = json!(href);
        assert!(parse(&value).is_err(), "{href}");
    }
    for ok in [
        "#sezione-2",
        "index.html",
        "https://maps.example/x?y=1",
        "mailto:a@b.example",
    ] {
        let mut value = sample();
        value["pages"][0]["blocks"][0]["action"]["href"] = json!(ok);
        assert!(parse(&value).is_ok(), "{ok}");
    }
}

#[test]
fn images_only_from_assets_or_https() {
    for src in [
        "../etc/passwd.png",
        "assets/../x.png",
        "file:///x.png",
        "assets/x.exe",
        "data:image/png;base64,AA",
        "assets/a b.png",
    ] {
        assert!(escape::image(src).is_err(), "{src}");
    }
    assert!(escape::image("assets/logo_1.svg").is_ok());
    assert!(escape::image("https://cdn.example/a.png").is_ok());
}

#[test]
fn structure_rules_hold() {
    let mut value = sample();
    value["pages"][0]["slug"] = json!("home");
    assert_eq!(parse(&value), Err(ForgeError::Invalid("index_missing")));
    let mut value = sample();
    value["pages"][1]["slug"] = json!("index");
    assert_eq!(parse(&value), Err(ForgeError::Invalid("slug")));
    let mut value = sample();
    value["theme"]["accent"] = json!("red;}body{display:none");
    assert_eq!(parse(&value), Err(ForgeError::Invalid("color")));
    let mut value = sample();
    value["extra"] = json!(1);
    assert_eq!(parse(&value), Err(ForgeError::Malformed));
    let mut value = sample();
    value["pages"][0]["blocks"][0]["kind"] = json!("script");
    assert_eq!(parse(&value), Err(ForgeError::Malformed));
    let mut value = sample();
    value["base_url"] = json!("http://x.example");
    assert_eq!(parse(&value), Err(ForgeError::Invalid("base_url")));
}

#[test]
fn button_text_keeps_contrast() {
    assert_eq!(ink("#ffffff"), "#0b0f19");
    assert_eq!(ink("#000000"), "#ffffff");
    assert_eq!(ink("#1d4ed8"), "#ffffff");
    assert_eq!(ink("#fde047"), "#0b0f19");
}

#[test]
fn writing_needs_an_empty_real_directory() {
    let base = std::env::temp_dir().join(format!("site-forge-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&base));
    std::fs::create_dir_all(&base).expect("dir");
    let site = parse(&sample()).expect("valid");
    let files = build(&site).expect("build");
    assert_eq!(
        write(Path::new("relative"), &files),
        Err(ForgeError::Invalid("out_dir"))
    );
    let built = write(&base, &files).expect("write");
    assert_eq!(built.len(), 5);
    assert_eq!(
        write(&base, &files),
        Err(ForgeError::Invalid("out_dir_not_empty"))
    );
    #[cfg(unix)]
    {
        let link = base.with_extension("link");
        drop(std::fs::remove_file(&link));
        std::os::unix::fs::symlink(&base, &link).expect("symlink");
        assert_eq!(write(&link, &files), Err(ForgeError::Invalid("out_dir")));
        drop(std::fs::remove_file(&link));
    }
    drop(std::fs::remove_dir_all(&base));
}
