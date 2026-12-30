use std::path::Path;

#[cfg(unix)]
pub fn free_bytes(folder: &Path) -> Option<u64> {
    let told = rustix::fs::statvfs(folder).ok()?;
    told.f_bavail.checked_mul(told.f_frsize)
}

#[cfg(windows)]
pub fn free_bytes(folder: &Path) -> Option<u64> {
    bridge_win_sys::disk::free_bytes(folder)
}

#[cfg(test)]
mod tests {
    use super::free_bytes;

    #[test]
    fn a_real_folder_has_room_and_one_that_is_not_there_says_nothing() {
        let here = std::env::temp_dir();
        assert!(free_bytes(&here).is_some_and(|bytes| bytes > 0));
        assert_eq!(free_bytes(&here.join("não-existe-esta-pasta")), None);
    }
}
