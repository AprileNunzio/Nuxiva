#![allow(unsafe_code)]

use solar_domain::{SolarError, SolarResult};
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};

const ENTROPY: &[u8] = b"nuxiva-solar-key-v1";

fn failure(key: &'static str, error: &windows::core::Error) -> SolarError {
    SolarError::crypto(key).with_detail(error.to_string())
}

fn blob(bytes: &[u8]) -> SolarResult<CRYPT_INTEGER_BLOB> {
    Ok(CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(bytes.len())
            .map_err(|_| SolarError::limit("solar.error.winsys.dpapi_size"))?,
        pbData: bytes.as_ptr().cast_mut(),
    })
}

unsafe fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    if out.pbData.is_null() {
        return Vec::new();
    }
    let copy = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
    let _ = unsafe { LocalFree(Some(HLOCAL(out.pbData.cast()))) };
    copy
}

pub fn protect(plain: &[u8]) -> SolarResult<Vec<u8>> {
    let input = blob(plain)?;
    let entropy = blob(ENTROPY)?;
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptProtectData(
            &input,
            None,
            Some(&entropy),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    }
    .map_err(|e| failure("solar.error.winsys.dpapi_protect", &e))?;
    Ok(unsafe { take(output) })
}

pub fn unprotect(sealed: &[u8]) -> SolarResult<Vec<u8>> {
    let input = blob(sealed)?;
    let entropy = blob(ENTROPY)?;
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptUnprotectData(
            &input,
            None,
            Some(&entropy),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    }
    .map_err(|e| failure("solar.error.winsys.dpapi_unprotect", &e))?;
    Ok(unsafe { take(output) })
}
