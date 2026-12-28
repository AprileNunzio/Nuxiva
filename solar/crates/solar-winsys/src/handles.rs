#![allow(unsafe_code)]

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};

use solar_domain::{SolarError, SolarResult};
use windows::Win32::Foundation::{HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation};
use windows::Win32::Security::SECURITY_ATTRIBUTES;
use windows::Win32::System::Pipes::CreatePipe;

pub fn raw(handle: &OwnedHandle) -> HANDLE {
    HANDLE(handle.as_raw_handle())
}

pub fn own(handle: HANDLE) -> OwnedHandle {
    unsafe { OwnedHandle::from_raw_handle(handle.0 as RawHandle) }
}

pub struct Pipe {
    pub read: OwnedHandle,
    pub write: OwnedHandle,
}

pub fn pipe() -> SolarResult<Pipe> {
    let attributes = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
        lpSecurityDescriptor: std::ptr::null_mut(),
        bInheritHandle: true.into(),
    };
    let mut read = HANDLE::default();
    let mut write = HANDLE::default();
    unsafe { CreatePipe(&mut read, &mut write, Some(&attributes), 0) }
        .map_err(|e| SolarError::crypto("solar.error.winsys.pipe").with_detail(e.to_string()))?;
    let read = own(read);
    unsafe {
        SetHandleInformation(
            raw(&read),
            HANDLE_FLAG_INHERIT.0,
            windows::Win32::Foundation::HANDLE_FLAGS(0),
        )
    }
    .map_err(|e| SolarError::crypto("solar.error.winsys.pipe").with_detail(e.to_string()))?;
    Ok(Pipe {
        read,
        write: own(write),
    })
}
