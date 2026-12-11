use crate::spec::Stack;

pub type Template = (&'static str, &'static str);

macro_rules! templates {
    ($stack:literal: $($path:literal),+ $(,)?) => {
        &[$(($path, include_str!(concat!("../assets/", $stack, "/", $path)))),+]
    };
}

const REACT: &[Template] = templates!("react_ts":
    ".dockerignore", ".gitignore", "Dockerfile", "index.html", "nginx.conf", "package.json", "tsconfig.json",
    "vite.config.ts", "src/App.tsx", "src/Blocks.tsx", "src/Link.tsx", "src/main.tsx", "src/routing.ts", "src/types.ts",
);
const PHP: &[Template] =
    templates!("php": "Caddyfile", "Dockerfile", "public/index.php", "tests/smoke.sh");
const PYTHON: &[Template] = templates!("python":
    ".gitignore", "Dockerfile", "app/__init__.py", "app/main.py", "pyproject.toml", "requirements.txt", "requirements-dev.txt", "tests/test_app.py",
);
const RUST: &[Template] =
    templates!("rust": ".gitignore", "Cargo.toml", "Dockerfile", "src/main.rs");
const JAVA: &[Template] = templates!("java":
    ".gitignore", "Dockerfile", "pom.xml", "src/main/java/app/App.java", "src/test/java/app/AppTest.java",
);

#[must_use]
pub const fn of(stack: Stack) -> &'static [Template] {
    match stack {
        Stack::ReactTs => REACT,
        Stack::Php => PHP,
        Stack::Python => PYTHON,
        Stack::Rust => RUST,
        Stack::Java => JAVA,
    }
}
