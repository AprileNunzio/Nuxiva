#![allow(unsafe_code)]

use std::path::Path;

use solar_domain::{SolarError, SolarResult};
use windows::Win32::Foundation::{ERROR_SUCCESS, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    EXPLICIT_ACCESS_W, GRANT_ACCESS, GetNamedSecurityInfoW, SE_FILE_OBJECT, SetEntriesInAclW,
    SetNamedSecurityInfoW, TRUSTEE_IS_SID, TRUSTEE_IS_WELL_KNOWN_GROUP, TRUSTEE_W,
};
use windows::Win32::Security::{
    ACL, CONTAINER_INHERIT_ACE, DACL_SECURITY_INFORMATION, OBJECT_INHERIT_ACE,
    PSECURITY_DESCRIPTOR, PSID,
};
use windows::core::PWSTR;

use crate::wide::z;

const FILE_ALL_ACCESS: u32 = 0x001F_01FF;
const FILE_READ_EXECUTE: u32 = 0x0012_00A9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    ReadExecute,
    Full,
}

fn fail(code: u32) -> SolarError {
    SolarError::crypto("solar.error.winsys.acl").with_detail(format!("win32 {code}"))
}

pub fn grant(path: &Path, sid: PSID, access: Access) -> SolarResult<()> {
    let mut wide = z(path.as_os_str());
    let mut old: *mut ACL = std::ptr::null_mut();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    let status = unsafe {
        GetNamedSecurityInfoW(
            windows::core::PCWSTR(wide.as_mut_ptr()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(&mut old),
            None,
            &mut descriptor,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(fail(status.0));
    }
    let entry = EXPLICIT_ACCESS_W {
        grfAccessPermissions: match access {
            Access::ReadExecute => FILE_READ_EXECUTE,
            Access::Full => FILE_ALL_ACCESS,
        },
        grfAccessMode: GRANT_ACCESS,
        grfInheritance: CONTAINER_INHERIT_ACE | OBJECT_INHERIT_ACE,
        Trustee: TRUSTEE_W {
            TrusteeForm: TRUSTEE_IS_SID,
            TrusteeType: TRUSTEE_IS_WELL_KNOWN_GROUP,
            ptstrName: PWSTR(sid.0.cast()),
            ..Default::default()
        },
    };
    let mut merged: *mut ACL = std::ptr::null_mut();
    let built = unsafe { SetEntriesInAclW(Some(&[entry]), Some(old), &mut merged) };
    let outcome = if built == ERROR_SUCCESS {
        let applied = unsafe {
            SetNamedSecurityInfoW(
                windows::core::PCWSTR(wide.as_mut_ptr()),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                None,
                None,
                Some(merged),
                None,
            )
        };
        unsafe {
            LocalFree(Some(HLOCAL(merged.cast())));
        }
        if applied == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(fail(applied.0))
        }
    } else {
        Err(fail(built.0))
    };
    unsafe {
        LocalFree(Some(HLOCAL(descriptor.0)));
    }
    outcome
}
