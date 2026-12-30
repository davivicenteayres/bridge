use std::io;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const PROGRAM: &str = if cfg!(windows) {
    "bridge-host.exe"
} else {
    "bridge-host"
};
const WEIGH: &str = "--weigh";
const GOODBYE: Duration = Duration::from_secs(2);

pub struct Tunnel(Child);

impl Tunnel {
    pub fn open_to_weigh(folder: &Path) -> io::Result<Self> {
        Self::open(&folder.join(PROGRAM), &[WEIGH])
    }

    fn open(program: &Path, arguments: &[&str]) -> io::Result<Self> {
        let mut command = Command::new(program);
        command
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(crate::command::CREATE_NO_WINDOW);
        }
        command.spawn().map(Self)
    }

    #[must_use]
    pub fn process_id(&self) -> u32 {
        self.0.id()
    }
}

impl Drop for Tunnel {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        let started = Instant::now();
        while started.elapsed() < GOODBYE {
            if matches!(self.0.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        drop(self.0.kill());
        drop(self.0.wait());
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn the_host_leaves_as_soon_as_the_bridge_lets_go() {
        let tunnel = Tunnel::open(Path::new("/bin/cat"), &[]).unwrap();
        let started = Instant::now();
        drop(tunnel);
        assert!(started.elapsed() < GOODBYE);
    }

    #[test]
    fn a_host_that_does_not_leave_is_stopped() {
        let tunnel = Tunnel::open(Path::new("/bin/sleep"), &["60"]).unwrap();
        let started = Instant::now();
        drop(tunnel);
        assert!(started.elapsed() < GOODBYE + Duration::from_secs(5));
    }

    #[test]
    fn a_missing_host_is_an_error_and_not_a_panic() {
        assert!(Tunnel::open_to_weigh(Path::new("/nowhere")).is_err());
    }
}
