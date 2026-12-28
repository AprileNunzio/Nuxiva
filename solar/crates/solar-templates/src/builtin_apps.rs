use crate::Builtin;

pub const ALL: [Builtin; 4] = [
    Builtin {
        manifest: r#"
schema_version = 1
id = "windows-app"
name_key = "solar.profile.windows_app"
languages = ["rust"]
[toolchain]
requires = [{ id = "rust", version = "1" }]
[commands]
build = { capability = "RunScript", file = "scripts/build.ps1" }
test = { capability = "RunScript", file = "scripts/test.ps1" }
[artifacts]
outputs = ["target/release/*.exe"]
[checks]
required = ["clippy", "unit-tests", "signature"]
[permissions]
network = ["crates.io", "static.crates.io"]
"#,
        files: &[
            ("README.md", "# {{name}}\n"),
            (
                "Cargo.toml",
                "[package]\nname = \"{{slug}}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
            ),
            ("src/main.rs", "fn main() {}\n"),
            ("scripts/build.ps1", "cargo build --release\n"),
            (
                "scripts/test.ps1",
                "cargo clippy -- -D warnings\ncargo test\n",
            ),
        ],
    },
    Builtin {
        manifest: r#"
schema_version = 1
id = "android-app"
name_key = "solar.profile.android_app"
languages = ["kotlin", "rust"]
[toolchain]
requires = [{ id = "jdk", version = "21" }, { id = "android-sdk", version = "35" }, { id = "gradle", version = "8" }]
[commands]
build = { capability = "RunScript", file = "scripts/build.ps1" }
test = { capability = "RunScript", file = "scripts/test.ps1" }
run = { capability = "LaunchApp", target = "emulator" }
[artifacts]
outputs = ["app/build/outputs/**/*.apk", "app/build/outputs/**/*.aab"]
[checks]
required = ["lint", "unit-tests", "manifest-permissions"]
[permissions]
network = ["dl.google.com", "maven.google.com", "repo1.maven.org", "services.gradle.org"]
"#,
        files: &[
            ("README.md", "# {{name}}\n"),
            (
                "settings.gradle.kts",
                "rootProject.name = \"{{slug}}\"\ninclude(\":app\")\n",
            ),
            (
                "app/build.gradle.kts",
                "plugins { id(\"com.android.application\"); kotlin(\"android\") }\nandroid { namespace = \"app.nuxiva.generated\"; compileSdk = 35 }\n",
            ),
            (
                "app/src/main/AndroidManifest.xml",
                "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"><application android:label=\"@string/app_name\"/></manifest>\n",
            ),
            (
                "app/src/main/res/values/strings.xml",
                "<resources><string name=\"app_name\">{{name}}</string></resources>\n",
            ),
            ("scripts/build.ps1", "./gradlew assembleRelease\n"),
            ("scripts/test.ps1", "./gradlew lint test\n"),
        ],
    },
    Builtin {
        manifest: r#"
schema_version = 1
id = "chromeos"
name_key = "solar.profile.chromeos"
languages = ["typescript", "html"]
[toolchain]
requires = [{ id = "node", version = "22" }]
[commands]
build = { capability = "RunScript", file = "scripts/build.js" }
test = { capability = "RunScript", file = "scripts/test.js" }
[artifacts]
outputs = ["dist/**", "android/**/*.apk"]
[checks]
required = ["pwa", "manifest", "service-worker"]
[permissions]
network = ["registry.npmjs.org"]
"#,
        files: &[
            ("README.md", "# {{name}}\n"),
            (
                "src/manifest.webmanifest",
                "{\"name\": \"{{name}}\", \"short_name\": \"{{slug}}\", \"start_url\": \".\", \"display\": \"standalone\", \"icons\": []}\n",
            ),
            ("src/sw.js", "self.addEventListener('fetch', () => {});\n"),
            (
                "src/index.html",
                "<!doctype html>\n<html lang=\"it\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><link rel=\"manifest\" href=\"manifest.webmanifest\"><title>{{name}}</title></head><body></body></html>\n",
            ),
            (
                "scripts/build.js",
                "import { cpSync, mkdirSync } from 'node:fs';\nmkdirSync('dist', { recursive: true });\ncpSync('src', 'dist', { recursive: true });\n",
            ),
            (
                "scripts/test.js",
                "import { existsSync } from 'node:fs';\nif (!existsSync('src/sw.js')) process.exit(1);\n",
            ),
        ],
    },
    Builtin {
        manifest: r#"
schema_version = 1
id = "3d-cad"
name_key = "solar.profile.cad_3d"
languages = ["python"]
[toolchain]
requires = [{ id = "blender", version = "4" }]
[commands]
run = { capability = "LaunchApp", target = "blender" }
[artifacts]
outputs = ["export/*.gltf", "export/*.step", "export/*.dxf"]
[checks]
required = ["bridge-operations"]
"#,
        files: &[
            ("README.md", "# {{name}}\n"),
            ("scene/README.md", "Scene files for {{name}}.\n"),
            ("export/README.md", "Exports for {{name}}.\n"),
        ],
    },
];
