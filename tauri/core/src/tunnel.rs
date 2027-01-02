use std::io::{self, BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::language::{self, TOLD_IN};

pub const PROGRAM: &str = if cfg!(windows) {
    "bridge-host.exe"
} else {
    "bridge-host"
};
const WEIGH: &str = "--weigh";
pub(crate) const GOODBYE: Duration = Duration::from_secs(2);
const LONGEST_LINE: u64 = 2048;

pub type Hears = Arc<dyn Fn(&str) + Send + Sync>;

pub struct Tunnel(Child);

impl Tunnel {
    pub fn open_to_weigh(folder: &Path, hears: &Hears) -> io::Result<Self> {
        Self::open(&folder.join(PROGRAM), &[WEIGH], hears)
    }

    fn open(program: &Path, arguments: &[&str], hears: &Hears) -> io::Result<Self> {
        let mut child = start(program, arguments)?;
        if let Some(said) = child.stdout.take() {
            listen(said, Arc::clone(hears));
        }
        if let Some(said) = child.stderr.take() {
            listen(said, Arc::clone(hears));
        }
        Ok(Self(child))
    }

    #[must_use]
    pub fn process_id(&self) -> u32 {
        self.0.id()
    }
}

pub(crate) fn start(program: &Path, arguments: &[&str]) -> io::Result<Child> {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .env(TOLD_IN, language::now().code())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(crate::command::CREATE_NO_WINDOW);
    }
    command.spawn()
}

pub(crate) fn listen(said: impl Read + Send + 'static, hears: Hears) {
    std::thread::spawn(move || {
        let mut said = BufReader::new(said);
        let mut line = Vec::new();
        while matches!(
            said.by_ref()
                .take(LONGEST_LINE)
                .read_until(b'\n', &mut line),
            Ok(1..)
        ) {
            let text = String::from_utf8_lossy(&line);
            let text = text.trim();
            if !text.is_empty() {
                hears(text);
            }
            line.clear();
        }
    });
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
    use std::sync::Mutex;

    use super::*;

    fn deaf() -> Hears {
        Arc::new(|_| {})
    }

    #[test]
    fn the_host_is_told_the_language_of_the_bridge() {
        let script = ["-c", "printf %s \"$BRIDGE_LANGUAGE\""];
        let told = start(Path::new("/bin/sh"), &script).unwrap();
        let told = told.wait_with_output().unwrap();
        assert_eq!(told.stdout, b"pt");
    }

    #[test]
    fn what_the_host_says_reaches_the_bridge_line_by_line() {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&heard);
        let hears: Hears = Arc::new(move |line| kept.lock().unwrap().push(line.to_owned()));
        let script = "echo 'Ordens recusadas: 1 com assinatura errada'; echo 'não abriu' >&2; cat";
        let tunnel = Tunnel::open(Path::new("/bin/sh"), &["-c", script], &hears).unwrap();
        let started = Instant::now();
        while heard.lock().unwrap().len() < 2 && started.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(10));
        }
        drop(tunnel);
        let mut lines = heard.lock().unwrap().clone();
        lines.sort();
        assert_eq!(
            lines,
            ["Ordens recusadas: 1 com assinatura errada", "não abriu"]
        );
    }

    #[test]
    fn the_host_leaves_as_soon_as_the_bridge_lets_go() {
        let tunnel = Tunnel::open(Path::new("/bin/cat"), &[], &deaf()).unwrap();
        let started = Instant::now();
        drop(tunnel);
        assert!(started.elapsed() < GOODBYE);
    }

    #[test]
    fn a_host_that_does_not_leave_is_stopped() {
        let tunnel = Tunnel::open(Path::new("/bin/sleep"), &["60"], &deaf()).unwrap();
        let started = Instant::now();
        drop(tunnel);
        assert!(started.elapsed() < GOODBYE + Duration::from_secs(5));
    }

    #[test]
    fn a_missing_host_is_an_error_and_not_a_panic() {
        assert!(Tunnel::open_to_weigh(Path::new("/nowhere"), &deaf()).is_err());
    }
}
