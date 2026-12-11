pub mod archicad;
pub mod autocad;
pub mod blender;
pub mod ffmpeg;
pub mod freecad;
pub mod godot;
mod godot_scene;
pub mod job;
pub mod krita;
pub mod unity;
pub mod unreal;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::{AppConfig, Config};
use crate::error::{LinkError, LinkResult, check};
use crate::plan::{Arg, Invocation, Plan, WORK_DIR};
use crate::request::{App, Op, OpKind, Request};
use crate::workspace::{Location, Need, Workspace, extension, split_relative};

pub const MAX_IMPORT_BYTES: u64 = 2 << 30;
const ENV_KEEP: [&str; 19] = [
    "SYSTEMROOT",
    "WINDIR",
    "SYSTEMDRIVE",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "PROGRAMDATA",
    "PROGRAMFILES",
    "COMPUTERNAME",
    "USERNAME",
    "HOME",
    "LANG",
    "PATH",
    "XDG_RUNTIME_DIR",
    "TEMP",
    "TMP",
    "DISPLAY",
    "WAYLAND_DISPLAY",
    "XAUTHORITY",
];

pub trait Connector: Sync {
    fn app(&self) -> App;
    fn ops(&self) -> &'static [OpKind];
    fn imports(&self) -> &'static [&'static str];
    fn plan(&self, ctx: &Context<'_>, op: &Op) -> LinkResult<Plan>;
}

#[derive(Debug)]
pub struct Context<'a> {
    pub workspace: &'a Workspace,
    pub app: Option<&'a AppConfig>,
    pub location: &'a Location,
    pub project: PathBuf,
    pub writable: bool,
}

#[must_use]
pub fn connector(app: App) -> &'static dyn Connector {
    match app {
        App::Godot => &godot::Godot,
        App::Unity => &unity::Unity,
        App::Unreal => &unreal::Unreal,
        App::Blender => &blender::Blender,
        App::Autocad => &autocad::Autocad,
        App::Archicad => &archicad::Archicad,
        App::Freecad => &freecad::Freecad,
        App::Krita => &krita::Krita,
        App::Ffmpeg => &ffmpeg::Ffmpeg,
    }
}

fn needs_write(op: &Op) -> bool {
    !matches!(op, Op::Probe | Op::Query { .. })
}

pub fn plan(config: &Config, request: &Request) -> LinkResult<Plan> {
    let connector = connector(request.app);
    let kind = request.op.kind();
    if !connector.ops().contains(&kind) {
        return Err(LinkError::Unsupported("op"));
    }
    let need = if needs_write(&request.op) {
        Need::Write
    } else {
        Need::Read
    };
    let project = config.workspace.resolve(&request.project, need)?;
    let ctx = Context {
        workspace: &config.workspace,
        app: config.apps.get(&request.app),
        location: &request.project,
        project,
        writable: need == Need::Write,
    };
    let plan = connector.plan(&ctx, &request.op)?;
    check(plan.total_bytes() <= 64 << 20, "plan.bytes")?;
    Ok(plan)
}

impl Context<'_> {
    pub fn exe(&self) -> LinkResult<&Path> {
        self.app
            .and_then(|a| a.exe.as_deref())
            .ok_or(LinkError::Missing("app.exe"))
    }

    #[must_use]
    pub fn timeout(&self) -> u64 {
        self.app
            .map_or(crate::config::DEFAULT_TIMEOUT, |a| a.timeout_seconds)
    }

    pub fn target(&self, rel: &str, extensions: &[&str]) -> LinkResult<PathBuf> {
        let at = self.workspace.join(self.location, rel)?;
        let need = if self.writable {
            Need::Write
        } else {
            Need::Read
        };
        let path = self.workspace.resolve(&at, need)?;
        check(
            path.components().all(|c| c.as_os_str() != WORK_DIR),
            "path.reserved",
        )?;
        check(
            extensions.contains(&extension(&path).as_str()),
            "path.extension",
        )?;
        Ok(path)
    }

    #[must_use]
    pub fn work(&self, name: &str) -> PathBuf {
        self.project.join(WORK_DIR).join(name)
    }

    pub fn import(
        &self,
        connector: &dyn Connector,
        source: &Location,
        target: &str,
        plan: &mut Plan,
    ) -> LinkResult<PathBuf> {
        let from = self.workspace.resolve(source, Need::Read)?;
        let meta = fs::symlink_metadata(&from).map_err(|_| LinkError::Missing("import.source"))?;
        check(meta.is_file(), "import.source")?;
        check(meta.len() <= MAX_IMPORT_BYTES, "import.size")?;
        let ext = extension(&from);
        check(
            connector.imports().contains(&ext.as_str()),
            "import.extension",
        )?;
        let to = self.target(target, connector.imports())?;
        check(extension(&to) == ext, "import.extension")?;
        check(!to.exists(), "import.exists")?;
        plan.copies.push((from, to.clone()));
        Ok(to)
    }

    pub fn invocation(&self, args: Vec<Arg>, extra: &[(&str, String)]) -> LinkResult<Invocation> {
        let mut env: BTreeMap<String, String> = std::env::vars()
            .filter(|(k, _)| ENV_KEEP.contains(&k.to_ascii_uppercase().as_str()))
            .collect();
        for (key, value) in extra {
            env.insert((*key).to_owned(), value.clone());
        }
        Ok(Invocation {
            program: self.exe()?.to_path_buf(),
            args,
            cwd: self.existing_dir(),
            env,
            timeout_seconds: self.timeout(),
        })
    }

    #[must_use]
    pub fn existing_dir(&self) -> PathBuf {
        let mut dir = self.project.as_path();
        while !dir.is_dir() {
            match dir.parent() {
                Some(parent) => dir = parent,
                None => break,
            }
        }
        dir.to_path_buf()
    }

    pub fn folder(&self, rel: &str) -> LinkResult<PathBuf> {
        let at = self.workspace.join(self.location, rel)?;
        let path = self.workspace.resolve(&at, Need::Write)?;
        check(
            path.components().all(|c| c.as_os_str() != WORK_DIR),
            "path.reserved",
        )?;
        check(!path.is_file(), "path.not_folder")?;
        Ok(path)
    }

    pub fn ensure_absent(&self, rel: &str) -> LinkResult<PathBuf> {
        split_relative(rel)?;
        let path = self.project.join(rel);
        check(!path.exists(), "project.exists")?;
        Ok(path)
    }
}
