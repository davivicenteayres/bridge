use std::io;
use std::os::windows::io::AsRawHandle;

use windows_sys::Win32::Foundation::{
    HANDLE, HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE, SetHandleInformation,
};

/// Keeps the pipes this process was born with to itself: no process it starts from here on gets
/// them. Without this, any child started with inherited handles could write as if it were this one.
pub fn keep_stdio_from_children() -> io::Result<()> {
    keep(io::stdin().as_raw_handle())?;
    keep(io::stdout().as_raw_handle())?;
    keep(io::stderr().as_raw_handle())
}

fn keep(handle: HANDLE) -> io::Result<()> {
    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        return Ok(());
    }
    // SAFETY: the handle is one of this process, alive for the whole of its life, and the call
    // takes no pointers to memory of ours.
    if unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs::File;

    use windows_sys::Win32::Foundation::GetHandleInformation;

    use super::*;

    fn flags(handle: HANDLE) -> u32 {
        let mut flags = 0;
        // SAFETY: the handle is alive, and `flags` is a u32 of ours the call writes to.
        assert_ne!(unsafe { GetHandleInformation(handle, &raw mut flags) }, 0);
        flags
    }

    #[test]
    fn a_handle_that_children_would_get_stays_here() {
        let file = File::open(std::env::current_exe().unwrap()).unwrap();
        let handle = file.as_raw_handle();
        // SAFETY: the file is open for the whole test, and the call takes no pointers.
        let done =
            unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) };
        assert_ne!(done, 0);
        assert_ne!(flags(handle) & HANDLE_FLAG_INHERIT, 0);
        keep(handle).unwrap();
        assert_eq!(flags(handle) & HANDLE_FLAG_INHERIT, 0);
        keep_stdio_from_children().unwrap();
    }
}
