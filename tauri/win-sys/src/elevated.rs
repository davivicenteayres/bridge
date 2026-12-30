use std::ffi::c_void;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

pub fn is_elevated() -> io::Result<bool> {
    let mut raw: HANDLE = null_mut();
    // SAFETY: GetCurrentProcess takes nothing and returns a constant that needs no closing.
    let process = unsafe { GetCurrentProcess() };
    // SAFETY: `process` is this process and `raw` is a local the call writes.
    let ok = unsafe { OpenProcessToken(process, TOKEN_QUERY, &raw mut raw) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `raw` is the token OpenProcessToken just returned: valid, and owned by nobody else.
    let token = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut elevation = TOKEN_ELEVATION::default();
    let length = u32::try_from(size_of::<TOKEN_ELEVATION>()).map_err(io::Error::other)?;
    let mut written = 0;
    // SAFETY: the token is alive, and `elevation` has the `length` bytes the call may write.
    let ok = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenElevation,
            (&raw mut elevation).cast::<c_void>(),
            length,
            &raw mut written,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(elevation.TokenIsElevated != 0)
}
