#![allow(unsafe_code)]

use std::os::windows::io::OwnedHandle;

use solar_domain::{SolarError, SolarResult};
use solar_exec::Limits;
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
    JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOB_OBJECT_UILIMIT_DESKTOP,
    JOB_OBJECT_UILIMIT_DISPLAYSETTINGS, JOB_OBJECT_UILIMIT_EXITWINDOWS,
    JOB_OBJECT_UILIMIT_GLOBALATOMS, JOB_OBJECT_UILIMIT_HANDLES, JOB_OBJECT_UILIMIT_READCLIPBOARD,
    JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS, JOB_OBJECT_UILIMIT_WRITECLIPBOARD,
    JOBOBJECT_BASIC_UI_RESTRICTIONS, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectBasicUIRestrictions, JobObjectExtendedLimitInformation, SetInformationJobObject,
    TerminateJobObject,
};

use crate::handles::{own, raw};

fn fail(e: &windows::core::Error) -> SolarError {
    SolarError::crypto("solar.error.winsys.job").with_detail(e.to_string())
}

#[derive(Debug)]
pub struct Job(OwnedHandle);

impl Job {
    pub fn create(limits: &Limits) -> SolarResult<Self> {
        let handle = unsafe { CreateJobObjectW(None, None) }.map_err(|e| fail(&e))?;
        let job = Self(own(handle));
        let mut extended = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        extended.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            | JOB_OBJECT_LIMIT_PROCESS_MEMORY
            | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
            | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
        extended.BasicLimitInformation.ActiveProcessLimit = limits.max_processes;
        extended.ProcessMemoryLimit = usize::try_from(limits.memory_bytes).unwrap_or(usize::MAX);
        unsafe {
            SetInformationJobObject(
                raw(&job.0),
                JobObjectExtendedLimitInformation,
                std::ptr::addr_of!(extended).cast(),
                u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>()).unwrap_or(0),
            )
        }
        .map_err(|e| fail(&e))?;
        let ui = JOBOBJECT_BASIC_UI_RESTRICTIONS {
            UIRestrictionsClass: JOB_OBJECT_UILIMIT_DESKTOP
                | JOB_OBJECT_UILIMIT_DISPLAYSETTINGS
                | JOB_OBJECT_UILIMIT_EXITWINDOWS
                | JOB_OBJECT_UILIMIT_GLOBALATOMS
                | JOB_OBJECT_UILIMIT_HANDLES
                | JOB_OBJECT_UILIMIT_READCLIPBOARD
                | JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS
                | JOB_OBJECT_UILIMIT_WRITECLIPBOARD,
        };
        unsafe {
            SetInformationJobObject(
                raw(&job.0),
                JobObjectBasicUIRestrictions,
                std::ptr::addr_of!(ui).cast(),
                u32::try_from(size_of::<JOBOBJECT_BASIC_UI_RESTRICTIONS>()).unwrap_or(0),
            )
        }
        .map_err(|e| fail(&e))?;
        Ok(job)
    }

    pub fn assign(&self, process: &OwnedHandle) -> SolarResult<()> {
        unsafe { AssignProcessToJobObject(raw(&self.0), raw(process)) }.map_err(|e| fail(&e))
    }

    pub fn terminate(&self) -> SolarResult<()> {
        unsafe { TerminateJobObject(raw(&self.0), 1) }.map_err(|e| fail(&e))
    }
}
