use std::fs;
use std::path::PathBuf;

use crate::{AssetSource, DirAssets, render_bytes};

fn fixture(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("solar-dir-assets-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("assets")).expect("dirs");
    fs::write(dir.join("index.html"), b"<html></html>").expect("index");
    fs::write(dir.join("assets/app-abc123.js"), b"let a=1;").expect("js");
    fs::write(dir.join("assets/font.woff2"), [0u8, 1, 2]).expect("font");
    fs::write(dir.join("secret.exe"), b"x").expect("exe");
    dir
}

#[test]
fn serves_index_files_and_spa_fallback() {
    let dir = fixture("a");
    let src = DirAssets::new(&dir).expect("src");
    let root = src.bytes_asset("/").expect("ok").expect("index");
    assert_eq!(root.content_type, "text/html; charset=utf-8");
    assert!(!root.immutable);
    let route = src
        .bytes_asset("/finestre/file")
        .expect("ok")
        .expect("fallback");
    assert_eq!(route.body, b"<html></html>");
    let js = src
        .bytes_asset("/assets/app-abc123.js")
        .expect("ok")
        .expect("js");
    assert!(js.immutable);
    assert_eq!(js.content_type, "text/javascript; charset=utf-8");
    let font = src
        .bytes_asset("/assets/font.woff2")
        .expect("ok")
        .expect("font");
    assert_eq!(font.body, vec![0, 1, 2]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn refuses_traversal_hidden_and_unknown_types() {
    let dir = fixture("b");
    let src = DirAssets::new(&dir).expect("src");
    for path in [
        "/../etc/passwd",
        "/assets/../index.html",
        "/%2e%2e/x",
        "/.env",
        "/assets//app.js",
        "/a\\b.js",
        "/secret.exe",
        "/assets/missing.js",
        "relative",
    ] {
        assert!(src.bytes_asset(path).expect("no error").is_none(), "{path}");
    }
    let _ = fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn symlinks_cannot_escape_the_root() {
    let dir = fixture("c");
    let outside = std::env::temp_dir().join(format!("solar-outside-{}", std::process::id()));
    fs::write(&outside, b"secret").expect("outside");
    std::os::unix::fs::symlink(&outside, dir.join("assets/leak.js")).expect("link");
    let src = DirAssets::new(&dir).expect("src");
    assert!(src.bytes_asset("/assets/leak.js").expect("ok").is_none());
    let _ = fs::remove_file(outside);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn rejects_missing_root_and_oversized_files() {
    assert!(DirAssets::new(&PathBuf::from("/nonexistent-solar-root")).is_err());
    let dir = fixture("d");
    let big = fs::File::create(dir.join("assets/big.js")).expect("big");
    big.set_len(crate::MAX_ASSET_BYTES + 1).expect("len");
    let src = DirAssets::new(&dir).expect("src");
    assert!(src.bytes_asset("/assets/big.js").is_err());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn render_bytes_sets_cache_and_keeps_security_headers() {
    let immutable = String::from_utf8(render_bytes("text/css", b"a{}", true)).expect("utf8");
    assert!(immutable.contains("Cache-Control: public, max-age=31536000, immutable"));
    assert!(!immutable.contains("no-store"));
    assert!(immutable.contains("Strict-Transport-Security"));
    assert!(immutable.contains("Content-Length: 3"));
    let mutable = String::from_utf8(render_bytes("text/html", b"x", false)).expect("utf8");
    assert!(mutable.contains("Cache-Control: no-cache"));
}
