use serde::{Deserialize, Serialize};
use solar_domain::SolarResult;

use crate::risk::Risk;
use crate::text::{host, ident, line};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Interpreter {
    Python,
    PowerShell,
    Node,
    Cmd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shell {
    PowerShell,
    Cmd,
    Wsl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Manager {
    Winget,
    Pip,
    Npm,
    Cargo,
    Nuget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bridge {
    Autocad,
    Archicad,
    Blender,
    Freecad,
    Godot,
    Ffmpeg,
    Unity,
    Unreal,
    Krita,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Capability {
    ReadFile {
        path: String,
    },
    WriteFile {
        path: String,
    },
    DeleteFile {
        path: String,
    },
    ReadOutside {
        path: String,
    },
    WriteOutside {
        path: String,
    },
    RunScript {
        interpreter: Interpreter,
        file: String,
    },
    RunShell {
        shell: Shell,
        line: String,
    },
    InstallPackage {
        manager: Manager,
        name: String,
        version: String,
    },
    NetConnect {
        host: String,
        port: u16,
    },
    LaunchApp {
        exe: String,
    },
    Bridge {
        app: Bridge,
        operation: String,
    },
    ClipboardRead,
    ScreenCapture,
    McpCall {
        server: String,
        tool: String,
    },
}

pub const MAX_PATH: usize = 240;
pub const MAX_LINE: usize = 4096;

impl Capability {
    pub fn read_file(path: &str) -> SolarResult<Self> {
        Ok(Self::ReadFile {
            path: line(path, MAX_PATH, "solar.error.guard.path")?,
        })
    }

    pub fn write_file(path: &str) -> SolarResult<Self> {
        Ok(Self::WriteFile {
            path: line(path, MAX_PATH, "solar.error.guard.path")?,
        })
    }

    pub fn delete_file(path: &str) -> SolarResult<Self> {
        Ok(Self::DeleteFile {
            path: line(path, MAX_PATH, "solar.error.guard.path")?,
        })
    }

    pub fn read_outside(path: &str) -> SolarResult<Self> {
        Ok(Self::ReadOutside {
            path: line(path, MAX_PATH, "solar.error.guard.path")?,
        })
    }

    pub fn write_outside(path: &str) -> SolarResult<Self> {
        Ok(Self::WriteOutside {
            path: line(path, MAX_PATH, "solar.error.guard.path")?,
        })
    }

    pub fn run_script(interpreter: Interpreter, file: &str) -> SolarResult<Self> {
        Ok(Self::RunScript {
            interpreter,
            file: line(file, MAX_PATH, "solar.error.guard.path")?,
        })
    }

    pub fn run_shell(shell: Shell, command: &str) -> SolarResult<Self> {
        Ok(Self::RunShell {
            shell,
            line: line(command, MAX_LINE, "solar.error.guard.command")?,
        })
    }

    pub fn install_package(manager: Manager, name: &str, version: &str) -> SolarResult<Self> {
        Ok(Self::InstallPackage {
            manager,
            name: ident(name, 128, "solar.error.guard.package")?,
            version: ident(version, 64, "solar.error.guard.version")?,
        })
    }

    pub fn net_connect(target: &str, port: u16) -> SolarResult<Self> {
        Ok(Self::NetConnect {
            host: host(target)?,
            port,
        })
    }

    pub fn launch_app(exe: &str) -> SolarResult<Self> {
        Ok(Self::LaunchApp {
            exe: line(exe, MAX_PATH, "solar.error.guard.path")?,
        })
    }

    pub fn bridge(app: Bridge, operation: &str) -> SolarResult<Self> {
        Ok(Self::Bridge {
            app,
            operation: ident(operation, 64, "solar.error.guard.operation")?,
        })
    }

    pub fn mcp_call(server: &str, tool: &str) -> SolarResult<Self> {
        Ok(Self::McpCall {
            server: ident(server, 64, "solar.error.guard.server")?,
            tool: ident(tool, 64, "solar.error.guard.tool")?,
        })
    }

    #[must_use]
    pub const fn base_risk(&self) -> Risk {
        match self {
            Self::ReadFile { .. }
            | Self::WriteFile { .. }
            | Self::DeleteFile { .. }
            | Self::RunScript { .. } => Risk::Contained,
            Self::ReadOutside { .. }
            | Self::NetConnect { .. }
            | Self::Bridge { .. }
            | Self::ClipboardRead
            | Self::ScreenCapture
            | Self::McpCall { .. } => Risk::Personal,
            Self::WriteOutside { .. } => Risk::Files,
            Self::RunShell { .. } | Self::InstallPackage { .. } | Self::LaunchApp { .. } => {
                Risk::Critical
            }
        }
    }

    #[must_use]
    pub fn key(&self) -> String {
        match self {
            Self::ReadFile { path } => format!("read_file|{path}"),
            Self::WriteFile { path } => format!("write_file|{path}"),
            Self::DeleteFile { path } => format!("delete_file|{path}"),
            Self::ReadOutside { path } => format!("read_outside|{path}"),
            Self::WriteOutside { path } => format!("write_outside|{path}"),
            Self::RunScript { interpreter, file } => format!("run_script|{interpreter:?}|{file}"),
            Self::RunShell { shell, line } => format!("run_shell|{shell:?}|{line}"),
            Self::InstallPackage {
                manager,
                name,
                version,
            } => {
                format!("install|{manager:?}|{name}|{version}")
            }
            Self::NetConnect { host, port } => format!("net|{host}|{port}"),
            Self::LaunchApp { exe } => format!("launch|{exe}"),
            Self::Bridge { app, operation } => format!("bridge|{app:?}|{operation}"),
            Self::ClipboardRead => "clipboard_read".to_owned(),
            Self::ScreenCapture => "screen_capture".to_owned(),
            Self::McpCall { server, tool } => format!("mcp|{server}|{tool}"),
        }
    }
}
