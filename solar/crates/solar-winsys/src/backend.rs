use std::path::Path;
use std::sync::Mutex;

use solar_domain::{SolarError, SolarResult};
use solar_exec::{ExecBackend, Level, Outcome, Spec};

use crate::acl::{Access, grant};
use crate::container::ContainerSid;
use crate::job::Job;
use crate::spawn::run;

#[derive(Debug)]
pub struct AppContainerBackend {
    sid: ContainerSid,
    guard: Mutex<()>,
}

impl core::fmt::Debug for ContainerSid {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("ContainerSid")
    }
}

impl AppContainerBackend {
    pub fn new() -> SolarResult<Self> {
        Ok(Self {
            sid: ContainerSid::ensure()?,
            guard: Mutex::new(()),
        })
    }

    pub fn allow_read_execute(&self, path: &Path) -> SolarResult<()> {
        grant(path, self.sid.sid(), Access::ReadExecute)
    }
}

impl ExecBackend for AppContainerBackend {
    fn level(&self) -> Level {
        Level::Contained
    }

    fn run(&self, spec: &Spec) -> SolarResult<Outcome> {
        let _serial = self
            .guard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !spec.cwd.is_absolute() || !spec.program.is_absolute() {
            return Err(SolarError::invalid("solar.error.winsys.path"));
        }
        for writable in &spec.writable {
            std::fs::create_dir_all(writable)
                .map_err(|e| SolarError::io("solar.error.winsys.mkdir", &e))?;
            grant(writable, self.sid.sid(), Access::Full)?;
        }
        for (key, value) in &spec.env {
            if matches!(key.as_str(), "TEMP" | "TMP" | "LOCALAPPDATA") {
                std::fs::create_dir_all(value)
                    .map_err(|e| SolarError::io("solar.error.winsys.mkdir", &e))?;
            }
        }
        let job = Job::create(&spec.limits)?;
        run(spec, self.sid.sid(), &job)
    }
}
