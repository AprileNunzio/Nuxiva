#![allow(unsafe_code)]

use std::ffi::c_void;
use std::fs::File;
use std::os::windows::io::OwnedHandle;
use std::time::Instant;

use solar_domain::{SolarError, SolarResult};
use solar_exec::{Outcome, Spec, pump};
use windows::Win32::Foundation::{HANDLE, WAIT_TIMEOUT};
use windows::Win32::Security::{PSID, SECURITY_CAPABILITIES};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW,
    DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, GetExitCodeProcess, INFINITE,
    InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
    PROCESS_INFORMATION, ResumeThread, STARTF_USESTDHANDLES, STARTUPINFOEXW,
    UpdateProcThreadAttribute, WaitForSingleObject,
};
use windows::core::{PCWSTR, PWSTR};

use crate::handles::{Pipe, own, pipe, raw};
use crate::job::Job;
use crate::wide::{env_block, quote, z};

fn fail(key: &'static str, e: &windows::core::Error) -> SolarError {
    SolarError::crypto(key).with_detail(e.to_string())
}

pub fn run(spec: &Spec, sid: PSID, job: &Job) -> SolarResult<Outcome> {
    let started = Instant::now();
    let out: Pipe = pipe()?;
    let err: Pipe = pipe()?;
    let null = std::fs::OpenOptions::new()
        .read(true)
        .open("NUL")
        .map_err(|e| SolarError::io("solar.error.winsys.nul", &e))?;
    let stdin =
        windows::Win32::Foundation::HANDLE(std::os::windows::io::AsRawHandle::as_raw_handle(&null));
    unsafe {
        windows::Win32::Foundation::SetHandleInformation(
            stdin,
            windows::Win32::Foundation::HANDLE_FLAG_INHERIT.0,
            windows::Win32::Foundation::HANDLE_FLAG_INHERIT,
        )
    }
    .map_err(|e| fail("solar.error.winsys.nul", &e))?;

    let mut capabilities = SECURITY_CAPABILITIES {
        AppContainerSid: sid,
        Capabilities: std::ptr::null_mut(),
        CapabilityCount: 0,
        Reserved: 0,
    };
    let mut inherit: [HANDLE; 3] = [stdin, raw(&out.write), raw(&err.write)];

    let mut size = 0usize;
    let _ = unsafe { InitializeProcThreadAttributeList(None, 2, None, &mut size) };
    let mut buffer = vec![0u8; size];
    let list = LPPROC_THREAD_ATTRIBUTE_LIST(buffer.as_mut_ptr().cast());
    unsafe { InitializeProcThreadAttributeList(Some(list), 2, None, &mut size) }
        .map_err(|e| fail("solar.error.winsys.attributes", &e))?;
    let attributes = unsafe {
        UpdateProcThreadAttribute(
            list,
            0,
            PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize,
            Some(std::ptr::addr_of_mut!(capabilities).cast::<c_void>()),
            size_of::<SECURITY_CAPABILITIES>(),
            None,
            None,
        )
    }
    .and_then(|()| unsafe {
        UpdateProcThreadAttribute(
            list,
            0,
            PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
            Some(inherit.as_mut_ptr().cast::<c_void>()),
            size_of::<[HANDLE; 3]>(),
            None,
            None,
        )
    });
    if let Err(e) = attributes {
        unsafe { DeleteProcThreadAttributeList(list) };
        return Err(fail("solar.error.winsys.attributes", &e));
    }

    let mut startup = STARTUPINFOEXW::default();
    startup.StartupInfo.cb = u32::try_from(size_of::<STARTUPINFOEXW>()).unwrap_or(0);
    startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    startup.StartupInfo.hStdInput = stdin;
    startup.StartupInfo.hStdOutput = raw(&out.write);
    startup.StartupInfo.hStdError = raw(&err.write);
    startup.lpAttributeList = list;

    let program = z(spec.program.as_os_str());
    let mut command_line: Vec<u16> = std::iter::once(quote(&spec.program.to_string_lossy()))
        .chain(spec.args.iter().map(|a| quote(a)))
        .collect::<Vec<_>>()
        .join(" ")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let environment = env_block(&spec.env);
    let cwd = z(spec.cwd.as_os_str());
    let mut info = PROCESS_INFORMATION::default();
    let created = unsafe {
        CreateProcessW(
            PCWSTR(program.as_ptr()),
            Some(PWSTR(command_line.as_mut_ptr())),
            None,
            None,
            true,
            EXTENDED_STARTUPINFO_PRESENT
                | CREATE_SUSPENDED
                | CREATE_UNICODE_ENVIRONMENT
                | CREATE_NO_WINDOW,
            Some(environment.as_ptr().cast::<c_void>()),
            PCWSTR(cwd.as_ptr()),
            &startup.StartupInfo,
            &mut info,
        )
    };
    unsafe { DeleteProcThreadAttributeList(list) };
    created.map_err(|e| fail("solar.error.winsys.spawn", &e))?;
    let process: OwnedHandle = own(info.hProcess);
    let thread: OwnedHandle = own(info.hThread);

    let Pipe {
        read: out_read,
        write: out_write,
    } = out;
    let Pipe {
        read: err_read,
        write: err_write,
    } = err;
    drop(out_write);
    drop(err_write);
    drop(null);

    if let Err(e) = job.assign(&process) {
        unsafe { windows::Win32::System::Threading::TerminateProcess(raw(&process), 1).ok() };
        return Err(e);
    }
    let out_reader = pump(File::from(out_read), spec.limits.max_output);
    let err_reader = pump(File::from(err_read), spec.limits.max_output);
    if unsafe { ResumeThread(raw(&thread)) } == u32::MAX {
        job.terminate()?;
        return Err(SolarError::crypto("solar.error.winsys.resume"));
    }
    drop(thread);

    let timeout = u32::try_from(spec.limits.timeout_ms).unwrap_or(INFINITE - 1);
    let waited = unsafe { WaitForSingleObject(raw(&process), timeout) };
    let timed_out = waited == WAIT_TIMEOUT;
    if timed_out {
        job.terminate()?;
        unsafe { WaitForSingleObject(raw(&process), 5000) };
    }
    let mut code = 0u32;
    let have_code = unsafe { GetExitCodeProcess(raw(&process), &mut code) }.is_ok();
    drop(process);
    let (stdout, cut_out) = out_reader.join().unwrap_or_default();
    let (stderr, cut_err) = err_reader.join().unwrap_or_default();
    Ok(Outcome {
        exit_code: if have_code && !timed_out {
            i32::try_from(code).ok().or(Some(-1))
        } else {
            None
        },
        stdout,
        stderr,
        truncated: cut_out || cut_err,
        timed_out,
        duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    })
}
