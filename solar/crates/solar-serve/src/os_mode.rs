use std::path::{Path, PathBuf};

use solar_console::{Asset, AssetSource, BytesAsset, DirAssets};
use solar_domain::{SolarError, SolarResult};
use solar_osapi::{OsApi, ProfileStorage};
use solar_settings::{Kind, Risk, Scope, SettingDef, Settings, Value};

use crate::assets::WebAssets;
use crate::fsutil;

fn user_file_ok(user: &str) -> bool {
    !user.is_empty()
        && user.len() <= 64
        && user
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

#[derive(Debug)]
pub struct FileProfiles {
    dir: PathBuf,
}

impl FileProfiles {
    pub fn open(state_dir: &Path) -> SolarResult<Self> {
        let dir = state_dir.join("profiles");
        std::fs::create_dir_all(&dir)
            .map_err(|e| SolarError::io("solar.error.serve.state_write", &e))?;
        Ok(Self { dir })
    }

    fn name(user: &str) -> SolarResult<String> {
        if user_file_ok(user) {
            Ok(format!("{user}.json"))
        } else {
            Err(SolarError::invalid("solar.error.osapi.user"))
        }
    }
}

impl ProfileStorage for FileProfiles {
    fn load(&self, user: &str) -> SolarResult<Option<Vec<u8>>> {
        fsutil::read_optional(&self.dir.join(Self::name(user)?))
    }

    fn save(&mut self, user: &str, bytes: Vec<u8>) -> SolarResult<()> {
        fsutil::write_atomic(&self.dir, &Self::name(user)?, &bytes)
    }
}

#[derive(Debug)]
pub struct OsAssets {
    dir: DirAssets,
    widgets: WebAssets,
}

impl OsAssets {
    pub fn open(root: &Path) -> SolarResult<Self> {
        Ok(Self {
            dir: DirAssets::new(root)?,
            widgets: WebAssets,
        })
    }
}

impl AssetSource for OsAssets {
    fn asset(&self, path: &str) -> Option<Asset> {
        if path == "/" || path == "/index.html" {
            return None;
        }
        self.widgets.asset(path)
    }

    fn bytes_asset(&self, path: &str) -> SolarResult<Option<BytesAsset>> {
        self.dir.bytes_asset(path)
    }
}

fn settings() -> SolarResult<Settings> {
    let mut settings = Settings::new();
    settings.register(SettingDef {
        id: "ui.theme".to_owned(),
        kind: Kind::Choice {
            options: ["light", "dark", "high_contrast"]
                .map(str::to_owned)
                .to_vec(),
        },
        default: Value::Text("light".to_owned()),
        scope: Scope::User,
        risk: Risk::Low,
        capability: None,
    })?;
    Ok(settings)
}

pub fn api(state_dir: &Path) -> SolarResult<OsApi> {
    Ok(OsApi::new(
        Box::new(NoDirectory),
        Box::new(FileProfiles::open(state_dir)?),
        settings()?,
    ))
}

#[derive(Debug)]
struct NoDirectory;

impl solar_osapi::Directory for NoDirectory {
    fn identity(&self, _user: &str) -> Option<solar_osapi::Identity> {
        None
    }
}
