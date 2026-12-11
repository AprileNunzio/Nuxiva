use std::collections::BTreeSet;

use serde_json::json;

use crate::{Project, Stack, WebError, generate, name_ok, relative_ok, write};

fn project(stack: &str) -> serde_json::Value {
    json!({
        "name": "forno-aurora",
        "stack": stack,
        "site": {
            "title": "Forno <Aurora>",
            "description": "Pane \"vero\"",
            "pages": [
                {"slug": "index", "title": "Home", "blocks": [{"kind": "hero", "heading": "Pane", "action": {"label": "Contatti", "href": "contatti.html"}}]},
                {"slug": "contatti", "title": "Contatti", "blocks": [{"kind": "contact", "email": "ciao@forno.example"}]}
            ]
        }
    })
}

fn parse(stack: &str) -> Project {
    Project::parse(&project(stack).to_string()).expect("valid")
}

fn paths(stack: &str) -> BTreeSet<String> {
    generate(&parse(stack))
        .expect("generate")
        .into_iter()
        .map(|f| f.path)
        .collect()
}

#[test]
fn every_stack_fills_all_placeholders() {
    for stack in ["react_ts", "php", "python", "rust", "java"] {
        for file in generate(&parse(stack)).expect("generate") {
            for token in [
                "{{NAME}}",
                "{{LANG}}",
                "{{TITLE_HTML}}",
                "{{DESCRIPTION_HTML}}",
            ] {
                assert!(!file.body.contains(token), "{stack} {}", file.path);
            }
            assert!(relative_ok(&file.path), "{}", file.path);
        }
    }
}

#[test]
fn stacks_ship_their_entry_points_and_pages() {
    let react = paths("react_ts");
    for p in [
        "package.json",
        "src/App.tsx",
        "src/content.json",
        "src/style.css",
        "nginx.conf",
        "Dockerfile",
        "README.md",
    ] {
        assert!(react.contains(p), "{p}");
    }
    assert!(paths("php").contains("site/contatti.html"));
    assert!(paths("python").contains("app/main.py"));
    assert!(paths("python").contains("pyproject.toml"));
    assert!(paths("rust").contains("site/index.html"));
    assert!(paths("java").contains("src/main/resources/public/index.html"));
}

#[test]
fn titles_are_escaped_and_names_substituted() {
    let files = generate(&parse("react_ts")).expect("generate");
    let index = files
        .iter()
        .find(|f| f.path == "index.html")
        .expect("index");
    assert!(index.body.contains("<title>Forno &lt;Aurora&gt;</title>"));
    assert!(index.body.contains("content=\"Pane &quot;vero&quot;\""));
    let package = files
        .iter()
        .find(|f| f.path == "package.json")
        .expect("package");
    assert!(package.body.contains("\"name\": \"forno-aurora\""));
    let content = files
        .iter()
        .find(|f| f.path == "src/content.json")
        .expect("content");
    let parsed: serde_json::Value = serde_json::from_str(&content.body).expect("json");
    assert_eq!(parsed["title"], "Forno <Aurora>");
}

#[test]
fn every_server_sends_security_headers() {
    for (stack, entry) in [
        ("php", "public/index.php"),
        ("python", "app/main.py"),
        ("rust", "src/main.rs"),
        ("java", "src/main/java/app/App.java"),
        ("react_ts", "nginx.conf"),
    ] {
        let files = generate(&parse(stack)).expect("generate");
        let body = &files.iter().find(|f| f.path == entry).expect("entry").body;
        let lower = body.to_lowercase();
        for header in [
            "content-security-policy",
            "strict-transport-security",
            "x-content-type-options",
            "referrer-policy",
            "permissions-policy",
        ] {
            assert!(lower.contains(header), "{stack} {header}");
        }
    }
}

#[test]
fn invalid_projects_are_refused() {
    for name in ["A", "-x", "x-", "a--b", "ab/../c", "nome con spazi", ""] {
        assert!(!name_ok(name), "{name}");
    }
    let mut value = project("rust");
    value["name"] = json!("../etc");
    assert_eq!(
        Project::parse(&value.to_string()),
        Err(WebError::Invalid("name"))
    );
    let mut value = project("cobol");
    value["name"] = json!("ok-name");
    assert_eq!(Project::parse(&value.to_string()), Err(WebError::Malformed));
    let mut value = project("php");
    value["site"]["pages"][0]["blocks"][0]["action"]["href"] = json!("javascript:alert(1)");
    assert!(Project::parse(&value.to_string()).is_err());
    for path in ["../x", "/etc/passwd", "a//b/../c", "a b", ""] {
        assert!(!relative_ok(path), "{path}");
    }
}

#[test]
fn projects_are_written_into_an_empty_folder() {
    let base = std::env::temp_dir().join(format!("web-forge-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&base));
    std::fs::create_dir_all(&base).expect("dir");
    let files = generate(&parse("php")).expect("generate");
    let written = write(&base, &files).expect("write");
    assert_eq!(written.len(), files.len());
    assert!(base.join("site/index.html").is_file());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(base.join("tests/smoke.sh"))
            .expect("meta")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o755);
    }
    assert!(write(&base, &files).is_err());
    drop(std::fs::remove_dir_all(&base));
    assert_eq!(Stack::Java.site_dir(), Some("src/main/resources/public"));
}
