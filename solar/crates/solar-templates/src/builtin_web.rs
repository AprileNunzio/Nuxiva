use crate::Builtin;

pub const ALL: [Builtin; 2] = [
    Builtin {
        manifest: r#"
schema_version = 1
id = "web-static"
name_key = "solar.profile.web_static"
languages = ["typescript", "html", "css"]
[toolchain]
requires = [{ id = "node", version = "22" }]
[commands]
build = { capability = "RunScript", file = "scripts/build.js" }
test = { capability = "RunScript", file = "scripts/test.js" }
[artifacts]
outputs = ["dist/**"]
[checks]
required = ["accessibility", "csp", "lighthouse"]
[permissions]
network = ["registry.npmjs.org"]
"#,
        files: &[
            ("README.md", "# {{name}}\n"),
            (
                "src/index.html",
                "<!doctype html>\n<html lang=\"it\">\n<head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{{name}}</title></head>\n<body><main data-i18n=\"app.title\"></main><script type=\"module\" src=\"main.js\"></script></body>\n</html>\n",
            ),
            ("src/i18n/it.json", "{\"app.title\": \"{{name}}\"}\n"),
            ("src/i18n/en.json", "{\"app.title\": \"{{name}}\"}\n"),
            (
                "scripts/build.js",
                "import { cpSync, mkdirSync } from 'node:fs';\nmkdirSync('dist', { recursive: true });\ncpSync('src', 'dist', { recursive: true });\n",
            ),
            (
                "scripts/test.js",
                "import { existsSync } from 'node:fs';\nif (!existsSync('src/index.html')) process.exit(1);\n",
            ),
        ],
    },
    Builtin {
        manifest: r#"
schema_version = 1
id = "web-app"
name_key = "solar.profile.web_app"
languages = ["rust", "typescript"]
[toolchain]
requires = [{ id = "rust", version = "1" }, { id = "node", version = "22" }]
[commands]
build = { capability = "RunScript", file = "scripts/build.ps1" }
test = { capability = "RunScript", file = "scripts/test.ps1" }
[artifacts]
outputs = ["target/release/*", "web/dist/**"]
[checks]
required = ["audit", "unit-tests", "e2e"]
[permissions]
network = ["crates.io", "static.crates.io", "registry.npmjs.org"]
"#,
        files: &[
            ("README.md", "# {{name}}\n"),
            (
                "Cargo.toml",
                "[package]\nname = \"{{slug}}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
            ),
            ("src/main.rs", "fn main() {}\n"),
            ("scripts/build.ps1", "cargo build --release\n"),
            ("scripts/test.ps1", "cargo test\n"),
        ],
    },
];
