use std::iter::once;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::null_mut;

use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

/// Bytes this user may still write in the disk that holds the folder, or nothing when it cannot be told.
pub fn free_bytes(folder: &Path) -> Option<u64> {
    let folder: Vec<u16> = folder.as_os_str().encode_wide().chain(once(0)).collect();
    let mut free = 0;
    // SAFETY: the path is a live, null-ended wide string, `free` is a live u64, and the two others may be null.
    let done =
        unsafe { GetDiskFreeSpaceExW(folder.as_ptr(), &raw mut free, null_mut(), null_mut()) };
    (done != 0).then_some(free)
}
