#![allow(unsafe_code)]

use solar_domain::{SolarError, SolarResult};
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Isolation::{
    CreateAppContainerProfile, DeriveAppContainerSidFromAppContainerName,
};
use windows::Win32::Security::PSID;
use windows::core::{HRESULT, PCWSTR, w};

static PROFILE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

const NAME: PCWSTR = w!("Nuxiva.Solar.Sandbox");

fn fail(e: &windows::core::Error) -> SolarError {
    SolarError::crypto("solar.error.winsys.container").with_detail(e.to_string())
}

pub struct ContainerSid(PSID);

unsafe impl Send for ContainerSid {}
unsafe impl Sync for ContainerSid {}

impl ContainerSid {
    pub fn ensure() -> SolarResult<Self> {
        let _serial = PROFILE_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let created = unsafe {
            CreateAppContainerProfile(
                NAME,
                w!("Nuxiva Solar Sandbox"),
                w!("Isolated execution for Nuxiva Solar projects"),
                None,
            )
        };
        match created {
            Ok(sid) => Ok(Self(sid)),
            Err(e) if e.code() == HRESULT(0x8007_00B7_u32.cast_signed()) => {
                let sid = unsafe { DeriveAppContainerSidFromAppContainerName(NAME) }
                    .map_err(|e| fail(&e))?;
                Ok(Self(sid))
            }
            Err(e) => Err(fail(&e)),
        }
    }

    pub const fn sid(&self) -> PSID {
        self.0
    }
}

impl Drop for ContainerSid {
    fn drop(&mut self) {
        unsafe {
            LocalFree(Some(HLOCAL(self.0.0)));
        }
    }
}
