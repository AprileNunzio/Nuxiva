#![allow(unsafe_code)]

use windows::Win32::Globalization::GetUserDefaultLocaleName;

#[must_use]
pub fn user_locale() -> Option<String> {
    let mut buffer = [0u16; 85];
    let written = unsafe { GetUserDefaultLocaleName(&mut buffer) };
    let length = usize::try_from(written).ok()?.checked_sub(1)?;
    String::from_utf16(buffer.get(..length)?).ok()
}
