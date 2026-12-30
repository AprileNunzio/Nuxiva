use serde::Serialize;

use crate::drawing::Drawing;
use crate::error::CadResult;
use crate::script::render;

pub const SCRIPT_NAME: &str = "nuxiva.scr";
pub const SEED_NAME: &str = "seed.dwg";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Budget {
    pub wall_seconds: u32,
    pub output_bytes: u32,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            wall_seconds: 180,
            output_bytes: 32 << 20,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CadPlan {
    pub script: String,
    pub expected: Vec<String>,
    pub budget: Budget,
}

#[must_use]
pub fn argv(core_console: &str, seed: &str, script: &str) -> Vec<String> {
    [core_console, "/i", seed, "/s", script, "/l", "en-US"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect()
}

impl CadPlan {
    pub fn new(drawing: &Drawing, budget: Budget) -> CadResult<Self> {
        drawing.validate()?;
        let output = format!("{}.dwg", drawing.name);
        Ok(Self {
            script: render(drawing, &output),
            expected: vec![output],
            budget,
        })
    }

    #[must_use]
    pub fn missing<'a>(&'a self, produced: &[String]) -> Vec<&'a str> {
        self.expected
            .iter()
            .map(String::as_str)
            .filter(|name| !produced.iter().any(|p| p == name))
            .collect()
    }
}
