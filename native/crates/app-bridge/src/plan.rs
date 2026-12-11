use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use crate::error::{LinkError, LinkResult};

pub const RESULT_MARK: &str = "NUXIVA_RESULT ";
pub const WORK_DIR: &str = ".nuxiva";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Arg {
    Plain(String),
    Keyed { key: String, value: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Invocation {
    pub program: PathBuf,
    pub args: Vec<Arg>,
    pub cwd: PathBuf,
    pub env: BTreeMap<String, String>,
    pub timeout_seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalCall {
    pub port: u16,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileWrite {
    pub path: PathBuf,
    #[serde(skip)]
    pub bytes: Vec<u8>,
    pub size: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Plan {
    pub writes: Vec<FileWrite>,
    pub copies: Vec<(PathBuf, PathBuf)>,
    pub dirs: Vec<PathBuf>,
    pub run: Option<Invocation>,
    pub call: Option<LocalCall>,
    pub expect: Vec<PathBuf>,
    pub result_file: Option<PathBuf>,
    pub notes: Vec<&'static str>,
    pub info: Value,
}

impl Plan {
    pub fn write(&mut self, path: PathBuf, bytes: Vec<u8>) {
        let size = bytes.len();
        self.writes.push(FileWrite { path, bytes, size });
    }

    #[must_use]
    pub fn total_bytes(&self) -> usize {
        self.writes
            .iter()
            .map(|w| w.size)
            .fold(0, usize::saturating_add)
    }
}

pub fn text(path: &Path) -> LinkResult<String> {
    path.to_str()
        .map(str::to_owned)
        .ok_or(LinkError::Invalid("path.encoding"))
}

#[must_use]
pub fn plain(items: &[&str]) -> Vec<Arg> {
    items.iter().map(|s| Arg::Plain((*s).to_owned())).collect()
}
