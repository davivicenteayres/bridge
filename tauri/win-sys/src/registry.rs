use std::io;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hive {
    CurrentUser,
    LocalMachine,
}

impl Hive {
    const fn key(self) -> HKEY {
        match self {
            Self::CurrentUser => HKEY_CURRENT_USER,
            Self::LocalMachine => HKEY_LOCAL_MACHINE,
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn found(error: u32) -> io::Result<bool> {
    match error {
        0 => Ok(true),
        ERROR_FILE_NOT_FOUND => Ok(false),
        other => Err(io::Error::from_raw_os_error(
            i32::try_from(other).map_err(io::Error::other)?,
        )),
    }
}

pub fn read_dword(hive: Hive, key: &str, value: &str) -> io::Result<Option<u32>> {
    let key = wide(key);
    let value = wide(value);
    let mut data: u32 = 0;
    let mut size = u32::try_from(size_of::<u32>()).map_err(io::Error::other)?;
    // SAFETY: `key` and `value` end with a zero, `data` has the `size` bytes the call may write, and the type is not asked for.
    let error = unsafe {
        RegGetValueW(
            hive.key(),
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut data).cast(),
            &raw mut size,
        )
    };
    Ok(found(error)?.then_some(data))
}

pub fn read_text(hive: Hive, key: &str, value: &str) -> io::Result<Option<String>> {
    let key = wide(key);
    let value = wide(value);
    let mut data = [0u16; 256];
    let mut size = u32::try_from(size_of_val(&data)).map_err(io::Error::other)?;
    // SAFETY: `key` and `value` end with a zero, `data` has the `size` bytes the call may write, and the type is not asked for.
    let error = unsafe {
        RegGetValueW(
            hive.key(),
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            data.as_mut_ptr().cast(),
            &raw mut size,
        )
    };
    if !found(error)? {
        return Ok(None);
    }
    let written = usize::try_from(size).map_err(io::Error::other)? / size_of::<u16>();
    let text = data
        .get(..written)
        .unwrap_or(&data)
        .split(|unit| *unit == 0)
        .next()
        .unwrap_or_default();
    String::from_utf16(text).map(Some).map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CURRENT_VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

    #[test]
    fn the_build_of_this_windows_is_a_number() -> io::Result<()> {
        let build = read_text(Hive::LocalMachine, CURRENT_VERSION, "CurrentBuildNumber")?;
        assert!(
            build
                .as_deref()
                .is_some_and(|build| build.parse::<u32>().is_ok()),
            "{build:?}"
        );
        Ok(())
    }

    #[test]
    fn a_value_or_a_key_that_does_not_exist_is_none() -> io::Result<()> {
        assert_eq!(
            read_dword(Hive::LocalMachine, CURRENT_VERSION, "BridgeNoSuchValue")?,
            None
        );
        assert_eq!(
            read_text(Hive::CurrentUser, r"Software\BridgeNoSuchKey", "Nada")?,
            None
        );
        Ok(())
    }

    #[test]
    fn a_value_of_another_type_is_an_error_not_a_wrong_number() {
        assert!(read_dword(Hive::LocalMachine, CURRENT_VERSION, "CurrentBuildNumber").is_err());
    }
}
