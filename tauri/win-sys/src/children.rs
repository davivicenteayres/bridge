use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{ERROR_INVALID_PARAMETER, FILETIME, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    WaitForSingleObject,
};

use crate::desktop::processes;

/// Waits for the processes with this name that this one started, and returns the ids still alive
/// when the patience ran out. A process that cannot be opened is gone.
pub fn wait_for_children(name: &str, patience: Duration) -> io::Result<Vec<u32>> {
    let until = Instant::now() + patience;
    let own = std::process::id();
    let mut alive = Vec::new();
    for child in processes()? {
        if child.parent != own || !child.name.eq_ignore_ascii_case(name) {
            continue;
        }
        // SAFETY: OpenProcess takes no pointers; a process that is gone only makes it return null.
        let raw = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, child.id) };
        if raw.is_null() {
            continue;
        }
        // SAFETY: `raw` is the process handle OpenProcess just returned: valid, and owned by nobody else.
        let process = unsafe { OwnedHandle::from_raw_handle(raw) };
        let left = until.saturating_duration_since(Instant::now()).as_millis();
        let left = u32::try_from(left).unwrap_or(u32::MAX - 1);
        // SAFETY: the process handle is alive for the call, which takes no pointers.
        if unsafe { WaitForSingleObject(process.as_raw_handle(), left) } != WAIT_OBJECT_0 {
            alive.push(child.id);
        }
    }
    Ok(alive)
}

/// Says whether no process with this id runs any more. One that exists but cannot be opened is not gone.
pub fn is_gone(id: u32) -> bool {
    // SAFETY: OpenProcess takes no pointers; a process that is gone only makes it return null.
    let raw = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, id) };
    if raw.is_null() {
        let why = io::Error::last_os_error().raw_os_error();
        return why.and_then(|code| u32::try_from(code).ok()) == Some(ERROR_INVALID_PARAMETER);
    }
    // SAFETY: `raw` is the process handle OpenProcess just returned: valid, and owned by nobody else.
    let process = unsafe { OwnedHandle::from_raw_handle(raw) };
    // SAFETY: the process handle is alive for the call, which takes no pointers.
    unsafe { WaitForSingleObject(process.as_raw_handle(), 0) == WAIT_OBJECT_0 }
}

/// Tells when this process started, in the system's own ticks, or nothing when it cannot be told.
pub fn started(id: u32) -> Option<u64> {
    // SAFETY: OpenProcess takes no pointers; a process that is gone only makes it return null.
    let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id) };
    if raw.is_null() {
        return None;
    }
    // SAFETY: `raw` is the process handle OpenProcess just returned: valid, and owned by nobody else.
    let process = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut times = [FILETIME::default(); 4];
    let [created, exited, kernel, user] = &mut times;
    // SAFETY: the handle is alive for the call, and the four pointers are to live, distinct FILETIMEs.
    let done =
        unsafe { GetProcessTimes(process.as_raw_handle(), created, exited, kernel, user) } != 0;
    let is_over = times[1].dwLowDateTime != 0 || times[1].dwHighDateTime != 0;
    (done && !is_over)
        .then(|| u64::from(times[0].dwHighDateTime) << 32 | u64::from(times[0].dwLowDateTime))
}

#[cfg(test)]
mod tests {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use super::wait_for_children;

    const PING: &str = "ping.exe";

    #[test]
    fn it_waits_for_the_children_with_that_name_and_names_who_stayed() {
        let mut child = Command::new(PING)
            .args(["-n", "300", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let other = wait_for_children("nenhum-com-este-nome.exe", Duration::from_secs(30));
        assert!(other.unwrap().is_empty());
        let short = wait_for_children(PING, Duration::from_millis(200)).unwrap();
        assert_eq!(short, [child.id()]);

        let asked = Instant::now();
        let killer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            child.kill().unwrap();
            child.wait().unwrap();
        });
        let gone = wait_for_children(PING, Duration::from_secs(30)).unwrap();
        assert!(gone.is_empty());
        assert!(asked.elapsed() < Duration::from_secs(20));
        killer.join().unwrap();
    }
}
