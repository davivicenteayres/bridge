#[cfg(unix)]
pub fn is_gone(pid: i64) -> bool {
    use rustix::io::Errno;
    use rustix::process::{Pid, test_kill_process};
    i32::try_from(pid)
        .ok()
        .and_then(Pid::from_raw)
        .is_none_or(|pid| test_kill_process(pid) == Err(Errno::SRCH))
}

#[cfg(windows)]
pub fn is_gone(pid: i64) -> bool {
    u32::try_from(pid).map_or(true, bridge_win_sys::children::is_gone)
}

#[cfg(target_os = "linux")]
pub fn started(pid: i64) -> Option<String> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let (_, after_name) = stat.rsplit_once(')')?;
    let ticks = after_name.split_whitespace().nth(19)?;
    let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
    Some(format!("{} {ticks}", boot.trim()))
}

#[cfg(all(unix, not(target_os = "linux")))]
pub fn started(pid: i64) -> Option<String> {
    let told = std::process::Command::new("ps")
        .args(["-o", "lstart=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .output()
        .ok()?;
    let text = String::from_utf8(told.stdout).ok()?;
    let text = text.trim();
    (told.status.success() && !text.is_empty()).then(|| text.to_owned())
}

#[cfg(windows)]
pub fn started(pid: i64) -> Option<String> {
    let id = u32::try_from(pid).ok()?;
    bridge_win_sys::children::started(id).map(|ticks| ticks.to_string())
}

#[cfg(test)]
mod tests {
    use std::process::{Command, Stdio};

    use super::{is_gone, started};

    #[test]
    fn a_process_is_gone_only_after_it_leaves() {
        let mut child = Command::new(if cfg!(windows) { "ping" } else { "sleep" })
            .args(if cfg!(windows) {
                &["-n", "60", "127.0.0.1"][..]
            } else {
                &["60"][..]
            })
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let pid = i64::from(child.id());
        assert!(!is_gone(pid));
        assert!(started(pid).is_some());
        assert_eq!(started(pid), started(pid));
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(is_gone(pid));
        assert_eq!(started(pid), None);
        assert!(!is_gone(i64::from(std::process::id())));
    }
}
