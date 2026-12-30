use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

pub const MAX_PROFILE_BYTES: usize = 65_536;
const MAX_PINNED: usize = 64;
const MAX_ICONS: usize = 256;
const MAX_WINDOWS: usize = 100;
const MAX_DESKTOPS: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Light,
    Dark,
    HighContrast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    It,
    En,
    Fr,
    Es,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskbarEdge {
    Bottom,
    Top,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowMode {
    Floating,
    Maximized,
    SnappedLeft,
    SnappedRight,
    Quarter(Corner),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    pub app: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub mode: WindowMode,
    pub desktop: u8,
    pub minimized: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesktopIcon {
    pub app: String,
    pub column: u16,
    pub row: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub theme: Theme,
    pub language: Language,
    pub accent: u32,
    pub taskbar: TaskbarEdge,
    pub pinned: Vec<String>,
    pub icons: Vec<DesktopIcon>,
    pub windows: Vec<WindowState>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            theme: Theme::Light,
            language: Language::It,
            accent: 0x0000_67c0,
            taskbar: TaskbarEdge::Bottom,
            pinned: Vec::new(),
            icons: Vec::new(),
            windows: Vec::new(),
        }
    }
}

fn app_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'_')
        })
}

fn percent(value: f32) -> bool {
    value.is_finite() && (0.0..=100.0).contains(&value)
}

impl WindowState {
    fn validate(&self) -> SolarResult<()> {
        let ok = app_ok(&self.app)
            && percent(self.x)
            && percent(self.y)
            && self.width >= 1.0
            && percent(self.width)
            && self.height >= 1.0
            && percent(self.height)
            && self.desktop < MAX_DESKTOPS;
        if ok {
            Ok(())
        } else {
            Err(SolarError::invalid("solar.error.profile.window"))
        }
    }
}

impl Profile {
    pub fn validate(&self) -> SolarResult<()> {
        if self.accent > 0x00ff_ffff {
            return Err(SolarError::invalid("solar.error.profile.accent"));
        }
        if self.pinned.len() > MAX_PINNED
            || self.icons.len() > MAX_ICONS
            || self.windows.len() > MAX_WINDOWS
        {
            return Err(SolarError::limit("solar.error.profile.size"));
        }
        if self.pinned.iter().any(|a| !app_ok(a))
            || self
                .icons
                .iter()
                .any(|i| !app_ok(&i.app) || i.column > 255 || i.row > 255)
        {
            return Err(SolarError::invalid("solar.error.profile.app"));
        }
        self.windows.iter().try_for_each(WindowState::validate)
    }

    pub fn from_json(bytes: &[u8]) -> SolarResult<Self> {
        if bytes.len() > MAX_PROFILE_BYTES {
            return Err(SolarError::limit("solar.error.profile.size"));
        }
        let profile: Self = serde_json::from_slice(bytes)
            .map_err(|_| SolarError::invalid("solar.error.profile.format"))?;
        profile.validate()?;
        Ok(profile)
    }

    pub fn to_json(&self) -> SolarResult<Vec<u8>> {
        self.validate()?;
        serde_json::to_vec(self).map_err(|_| SolarError::invalid("solar.error.profile.format"))
    }

    pub fn without_app(&mut self, app: &str) {
        self.pinned.retain(|a| a != app);
        self.icons.retain(|i| i.app != app);
        self.windows.retain(|w| w.app != app);
    }
}
