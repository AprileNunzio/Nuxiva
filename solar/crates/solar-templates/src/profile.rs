use serde::Deserialize;
use solar_domain::{SolarError, SolarResult};

pub const SCHEMA_VERSION: u32 = 1;
const MAX_MANIFEST: usize = 16 << 10;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Requirement {
    pub id: String,
    pub version: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Toolchain {
    #[serde(default)]
    pub requires: Vec<Requirement>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub capability: String,
    #[serde(default)]
    pub file: Option<String>,
    #[serde(default)]
    pub target: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Commands {
    #[serde(default)]
    pub build: Option<Command>,
    #[serde(default)]
    pub test: Option<Command>,
    #[serde(default)]
    pub run: Option<Command>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Artifacts {
    #[serde(default)]
    pub outputs: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checks {
    #[serde(default)]
    pub required: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Permissions {
    #[serde(default)]
    pub network: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub schema_version: u32,
    pub id: String,
    pub name_key: String,
    pub languages: Vec<String>,
    #[serde(default)]
    pub toolchain: Toolchain,
    #[serde(default)]
    pub commands: Commands,
    #[serde(default)]
    pub artifacts: Artifacts,
    #[serde(default)]
    pub checks: Checks,
    #[serde(default)]
    pub permissions: Permissions,
}

fn ident(value: &str, max: usize) -> bool {
    !value.is_empty()
        && value.len() <= max
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_'))
}

fn version(value: &str) -> bool {
    !value.is_empty() && value.len() <= 24 && value.chars().all(|c| c.is_ascii_digit() || c == '.')
}

fn host(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 253
        && !value.starts_with(['.', '-'])
        && !value.ends_with(['.', '-'])
        && !value.contains("..")
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-'))
}

fn relative(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 160
        && !value.starts_with('/')
        && !value.contains('\\')
        && !value.contains(':')
        && !value
            .split('/')
            .any(|p| p == ".." || p.is_empty() || p == ".")
}

fn command_ok(command: &Command) -> bool {
    match command.capability.as_str() {
        "RunScript" => command.file.as_deref().is_some_and(relative) && command.target.is_none(),
        "LaunchApp" => {
            command.target.as_deref().is_some_and(|t| ident(t, 32)) && command.file.is_none()
        }
        _ => false,
    }
}

impl Profile {
    fn validate(&self) -> SolarResult<()> {
        let bad = |key: &'static str| Err(SolarError::invalid(key));
        if self.schema_version != SCHEMA_VERSION {
            return bad("solar.error.template.schema");
        }
        if !ident(&self.id, 32)
            || !self.name_key.starts_with("solar.profile.")
            || self.name_key.len() > 64
        {
            return bad("solar.error.template.id");
        }
        if self.languages.is_empty()
            || self.languages.len() > 8
            || !self.languages.iter().all(|l| ident(l, 16))
        {
            return bad("solar.error.template.languages");
        }
        if self.toolchain.requires.len() > 16
            || !self
                .toolchain
                .requires
                .iter()
                .all(|r| ident(&r.id, 32) && version(&r.version))
        {
            return bad("solar.error.template.toolchain");
        }
        let commands = [
            &self.commands.build,
            &self.commands.test,
            &self.commands.run,
        ];
        if !commands.iter().filter_map(|c| c.as_ref()).all(command_ok) {
            return bad("solar.error.template.command");
        }
        if self.artifacts.outputs.len() > 16
            || !self
                .artifacts
                .outputs
                .iter()
                .all(|o| relative(&o.replace("**", "x").replace('*', "x")))
        {
            return bad("solar.error.template.artifacts");
        }
        if self.checks.required.len() > 16 || !self.checks.required.iter().all(|c| ident(c, 32)) {
            return bad("solar.error.template.checks");
        }
        if self.permissions.network.len() > 16 || !self.permissions.network.iter().all(|h| host(h))
        {
            return bad("solar.error.template.network");
        }
        Ok(())
    }
}

pub fn parse_profile(text: &str) -> SolarResult<Profile> {
    if text.len() > MAX_MANIFEST {
        return Err(SolarError::limit("solar.error.template.size"));
    }
    let profile: Profile = toml::from_str(text).map_err(|e| {
        SolarError::invalid("solar.error.template.parse").with_detail(e.to_string())
    })?;
    profile.validate()?;
    Ok(profile)
}
