use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::time::Duration;

const LOOKS_EVERY: Duration = Duration::from_millis(300);

fn says(line: &serde_json::Value) -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "{line}")?;
    out.flush()
}

fn main() -> io::Result<()> {
    let guests = std::env::var_os("KB_FAKE_GUESTS").map(PathBuf::from);
    std::thread::spawn(|| {
        drop(io::stdin().read_to_end(&mut Vec::new()));
        std::process::exit(0);
    });
    says(&serde_json::json!({"ready": {"version": 1}}))?;
    let mut said = None;
    loop {
        let text = guests.as_ref().map(std::fs::read_to_string);
        let now: Option<u64> = text
            .and_then(Result::ok)
            .and_then(|it| it.trim().parse().ok());
        if now.is_some() && now != said {
            says(&serde_json::json!({"guests": now}))?;
            said = now;
        }
        std::thread::sleep(LOOKS_EVERY);
    }
}
