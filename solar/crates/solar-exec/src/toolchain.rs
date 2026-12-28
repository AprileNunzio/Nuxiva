use std::collections::HashMap;
use std::path::{Path, PathBuf};

use solar_domain::{SolarError, SolarResult};
use solar_guard::{Interpreter, Shell};

#[derive(Debug, Clone, Default)]
pub struct Toolchains {
    interpreters: HashMap<String, PathBuf>,
}

fn key(name: &str) -> String {
    name.to_owned()
}

impl Toolchains {
    pub fn set_interpreter(&mut self, interpreter: Interpreter, path: &Path) -> SolarResult<()> {
        if !path.is_absolute() {
            return Err(SolarError::invalid("solar.error.exec.toolchain_path"));
        }
        self.interpreters
            .insert(key(&format!("{interpreter:?}")), path.to_path_buf());
        Ok(())
    }

    pub fn set_shell(&mut self, shell: Shell, path: &Path) -> SolarResult<()> {
        if !path.is_absolute() {
            return Err(SolarError::invalid("solar.error.exec.toolchain_path"));
        }
        self.interpreters
            .insert(key(&format!("shell:{shell:?}")), path.to_path_buf());
        Ok(())
    }

    pub fn interpreter(&self, interpreter: Interpreter) -> SolarResult<&Path> {
        self.interpreters
            .get(&format!("{interpreter:?}"))
            .map(PathBuf::as_path)
            .ok_or(SolarError::not_found("solar.error.exec.no_interpreter"))
    }

    pub fn shell(&self, shell: Shell) -> SolarResult<&Path> {
        self.interpreters
            .get(&format!("shell:{shell:?}"))
            .map(PathBuf::as_path)
            .ok_or(SolarError::not_found("solar.error.exec.no_shell"))
    }
}
