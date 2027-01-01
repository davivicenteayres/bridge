use std::fs::{File, TryLockError};
use std::path::Path;
use std::time::{Duration, Instant};

const LOCK_PATIENCE: Duration = Duration::from_millis(if cfg!(test) { 3000 } else { 200 });

pub fn lock_soon(file: &File) -> Result<(), TryLockError> {
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Err(TryLockError::WouldBlock) if start.elapsed() < LOCK_PATIENCE => {
                std::thread::sleep(Duration::from_millis(2));
            }
            told => return told,
        }
    }
}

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
    use std::fs::TryLockError;
    use std::time::Duration;

    use super::{free_bytes, lock_soon};

    #[test]
    fn a_lock_about_to_be_let_go_is_waited_for_and_a_kept_one_is_not() {
        let name = format!("bridge-host-lock-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let first = std::fs::File::create(&path).unwrap();
        let second = std::fs::File::create(&path).unwrap();
        lock_soon(&first).unwrap();
        assert!(matches!(lock_soon(&second), Err(TryLockError::WouldBlock)));
        let leaves = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            drop(first);
        });
        assert!(lock_soon(&second).is_ok());
        leaves.join().unwrap();
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_real_folder_has_room_and_one_that_is_not_there_says_nothing() {
        let here = std::env::temp_dir();
        assert!(free_bytes(&here).is_some_and(|bytes| bytes > 0));
        assert_eq!(free_bytes(&here.join("não-existe-esta-pasta")), None);
    }
}
