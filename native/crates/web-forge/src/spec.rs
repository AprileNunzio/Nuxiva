use serde::{Deserialize, Serialize};
use site_forge::Site;

use crate::error::{WebError, WebResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stack {
    ReactTs,
    Php,
    Python,
    Rust,
    Java,
}

impl Stack {
    #[must_use]
    pub const fn site_dir(self) -> Option<&'static str> {
        match self {
            Self::ReactTs => None,
            Self::Php | Self::Python | Self::Rust => Some("site"),
            Self::Java => Some("src/main/resources/public"),
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ReactTs => "React 19 + TypeScript + Vite",
            Self::Php => "PHP 8.3 + FrankenPHP",
            Self::Python => "Python 3.13 + FastAPI",
            Self::Rust => "Rust + axum",
            Self::Java => "Java 21 + Javalin",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub name: String,
    pub stack: Stack,
    pub site: Site,
}

#[must_use]
pub fn name_ok(name: &str) -> bool {
    (2..=48).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && name.bytes().next().is_some_and(|b| b.is_ascii_lowercase())
        && !name.ends_with('-')
        && !name.contains("--")
}

impl Project {
    pub fn parse(raw: &str) -> WebResult<Self> {
        let project: Self = serde_json::from_str(raw).map_err(|_| WebError::Malformed)?;
        if !name_ok(&project.name) {
            return Err(WebError::Invalid("name"));
        }
        project.site.validate()?;
        Ok(project)
    }
}
