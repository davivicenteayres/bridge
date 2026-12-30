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

#[cfg(test)]
mod tests {
    use std::process::{Command, Stdio};

    use super::is_gone;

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
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(is_gone(pid));
        assert!(!is_gone(i64::from(std::process::id())));
    }
}
