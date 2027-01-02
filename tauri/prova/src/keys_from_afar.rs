use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, ExitCode, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;

const MARK: &str = "prova: os pedidos de chave saem por uma pasta";
const PATIENCE: Duration = Duration::from_secs(60);

type Ears = Arc<Mutex<Option<ChildStdin>>>;

fn main() -> ExitCode {
    eprintln!("{MARK}");
    match stand_between() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(why) => {
            eprintln!("keys-from-afar: {why}");
            ExitCode::FAILURE
        }
    }
}

fn stand_between() -> io::Result<bool> {
    let program = std::env::current_exe()?;
    let beside = program.parent().unwrap_or(Path::new("."));
    let home = PathBuf::from(std::fs::read_to_string(beside.join("home.txt"))?.trim());
    let mut real = Command::new(beside.join("bridge-host-real.exe"))
        .args(std::env::args_os().skip(1))
        .env("USERPROFILE", &home)
        .env("APPDATA", home.join("AppData").join("Roaming"))
        .env("LOCALAPPDATA", home.join("AppData").join("Local"))
        .env("KB_FAKE_CLAUDE_HOME", &home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let ears: Ears = Arc::new(Mutex::new(real.stdin.take()));
    let hears = Arc::clone(&ears);
    std::thread::spawn(move || {
        let passed = each_line(io::stdin().lock(), |line| tell(&hears, line));
        *hears.lock().unwrap_or_else(PoisonError::into_inner) = None;
        passed
    });
    if let Some(says) = real.stdout.take() {
        let asks = home.join("window").join("asks");
        each_line(BufReader::new(says), |line| {
            let Some(number) = key_wanted(line) else {
                let mut out = io::stdout().lock();
                out.write_all(line)?;
                return out.flush();
            };
            hand_over(&asks, number, line)?;
            let (asks, ears) = (asks.clone(), Arc::clone(&ears));
            std::thread::spawn(move || wait_for(&asks, number).and_then(|it| tell(&ears, &it)));
            Ok(())
        })?;
    }
    Ok(real.wait()?.success())
}

fn each_line(
    mut from: impl BufRead,
    mut passes: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<()> {
    let mut line = Vec::new();
    while from.read_until(b'\n', &mut line)? > 0 {
        passes(&line)?;
        line.clear();
    }
    Ok(())
}

fn tell(ears: &Ears, line: &[u8]) -> io::Result<()> {
    let mut ears = ears.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(ears) = ears.as_mut() else {
        return Ok(());
    };
    ears.write_all(line)?;
    ears.flush()
}

fn key_wanted(line: &[u8]) -> Option<u64> {
    let said: Value = serde_json::from_slice(line).ok()?;
    said["asks"]["number"].as_u64()
}

fn hand_over(asks: &Path, number: u64, line: &[u8]) -> io::Result<()> {
    let part = asks.join(format!("{number}.part"));
    std::fs::write(&part, line)?;
    std::fs::rename(part, asks.join(format!("{number}.ask")))
}

fn wait_for(asks: &Path, number: u64) -> io::Result<Vec<u8>> {
    let said = asks.join(format!("{number}.said"));
    let until = Instant::now() + PATIENCE;
    loop {
        match std::fs::read(&said) {
            Ok(answer) => {
                std::fs::remove_file(said)?;
                return Ok(answer);
            }
            Err(why) if Instant::now() > until => return Err(why),
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_wish_for_a_key_is_taken_and_every_other_line_passes_as_it_came() {
        assert_eq!(key_wanted(br#"{"asks":{"number":7,"what":{}}}"#), Some(7));
        for other in [
            &br#"{"ready":true}"#[..],
            br#"{"news":{"asks":{"number":7}}}"#,
            b"not json \xff",
        ] {
            assert_eq!(key_wanted(other), None);
        }
        let said = b"{\"new\" : 1}\r\nlast \xff";
        let mut out = Vec::new();
        each_line(&said[..], |line| out.write_all(line)).unwrap();
        assert_eq!(out, said);
    }
}
