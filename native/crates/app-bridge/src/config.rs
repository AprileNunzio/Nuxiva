use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::error::{LinkError, LinkResult, check};
use crate::request::App;
use crate::workspace::{GrantSpec, Workspace, read_limited};

pub const MAX_CONFIG_BYTES: usize = 64 << 10;
pub const DEFAULT_TIMEOUT: u64 = 600;
pub const ARCHICAD_PORTS: std::ops::RangeInclusive<u16> = 19723..=19744;
const SHELLS: [&str; 12] = [
    "cmd",
    "powershell",
    "pwsh",
    "sh",
    "bash",
    "zsh",
    "python",
    "python3",
    "wscript",
    "cscript",
    "node",
    "mshta",
];

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppSpec {
    #[serde(default)]
    pub exe: Option<PathBuf>,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub timeout_seconds: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigSpec {
    pub grants: Vec<GrantSpec>,
    #[serde(default)]
    pub apps: BTreeMap<App, AppSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub exe: Option<PathBuf>,
    pub port: u16,
    pub timeout_seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub workspace: Workspace,
    pub apps: BTreeMap<App, AppConfig>,
}

fn stems(app: App) -> &'static [&'static str] {
    match app {
        App::Godot => &["godot"],
        App::Unity => &["unity"],
        App::Unreal => &["unrealeditor-cmd", "unrealeditor"],
        App::Blender => &["blender"],
        App::Autocad => &["accoreconsole"],
        App::Archicad => &[],
        App::Freecad => &["freecadcmd"],
        App::Krita => &["krita"],
        App::Ffmpeg => &["ffmpeg"],
    }
}

fn executable(app: App, raw: &Path) -> LinkResult<PathBuf> {
    check(raw.is_absolute(), "app.exe")?;
    let path = fs::canonicalize(raw).map_err(|_| LinkError::Missing("app.exe"))?;
    check(path.is_file(), "app.exe")?;
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    check(!SHELLS.contains(&stem.as_str()), "app.exe")?;
    check(stems(app).iter().any(|s| stem.starts_with(s)), "app.exe")?;
    Ok(path)
}

impl Config {
    pub fn from_spec(spec: ConfigSpec) -> LinkResult<Self> {
        let workspace = Workspace::new(spec.grants)?;
        let mut apps = BTreeMap::new();
        for (app, raw) in spec.apps {
            let exe = match (&raw.exe, app) {
                (Some(_), App::Archicad) => return Err(LinkError::Invalid("app.exe")),
                (Some(path), _) => Some(executable(app, path)?),
                (None, _) => None,
            };
            let port = raw.port.unwrap_or(*ARCHICAD_PORTS.start());
            check(
                app != App::Archicad || ARCHICAD_PORTS.contains(&port),
                "app.port",
            )?;
            let timeout_seconds = raw.timeout_seconds.unwrap_or(DEFAULT_TIMEOUT);
            check((5..=7200).contains(&timeout_seconds), "app.timeout")?;
            apps.insert(
                app,
                AppConfig {
                    exe,
                    port,
                    timeout_seconds,
                },
            );
        }
        Ok(Self { workspace, apps })
    }

    pub fn parse(raw: &str) -> LinkResult<Self> {
        let spec: ConfigSpec = serde_json::from_str(raw).map_err(|_| LinkError::Malformed)?;
        Self::from_spec(spec)
    }

    pub fn load(path: &Path) -> LinkResult<Self> {
        check(path.is_absolute(), "config.path")?;
        let bytes = read_limited(path, MAX_CONFIG_BYTES)?;
        let raw = String::from_utf8(bytes).map_err(|_| LinkError::Malformed)?;
        Self::parse(&raw)
    }
}
