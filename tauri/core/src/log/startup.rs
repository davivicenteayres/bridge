use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::{Area, BridgeLog, Level};

pub fn startup_line(step: &str, elapsed: Duration) -> String {
    format!("subida: {step} ({} ms desde o começo)", elapsed.as_millis())
}

#[derive(Default)]
struct Steps {
    log: Option<Arc<BridgeLog>>,
    waiting: Vec<String>,
}

pub struct Startup {
    began: Instant,
    steps: Mutex<Steps>,
}

impl Startup {
    pub fn new(began: Instant) -> Self {
        Self {
            began,
            steps: Mutex::default(),
        }
    }

    pub fn step(&self, step: &str) {
        self.step_at(step, Instant::now());
    }

    pub fn step_at(&self, step: &str, now: Instant) {
        let line = startup_line(step, now.saturating_duration_since(self.began));
        let mut steps = self.steps.lock().unwrap_or_else(PoisonError::into_inner);
        match &steps.log {
            Some(log) => log.write(Level::Info, Area::App, &line),
            None => steps.waiting.push(line),
        }
    }

    pub fn log_to(&self, log: Arc<BridgeLog>) {
        let mut steps = self.steps.lock().unwrap_or_else(PoisonError::into_inner);
        for line in steps.waiting.drain(..) {
            log.write(Level::Info, Area::App, &line);
        }
        steps.log = Some(log);
    }

    pub fn waiting(&self) -> Vec<String> {
        self.steps
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .waiting
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log::LogFile;

    #[test]
    fn each_step_says_how_long_since_the_bridge_began() {
        assert_eq!(
            startup_line("a janela abriu", Duration::from_millis(7_320)),
            "subida: a janela abriu (7320 ms desde o começo)"
        );
        assert_eq!(
            startup_line("o .setup começou", Duration::ZERO),
            "subida: o .setup começou (0 ms desde o começo)"
        );
    }

    #[test]
    fn steps_before_the_log_opens_wait_and_are_written_when_it_does() {
        let began = Instant::now();
        let startup = Startup::new(began);
        startup.step_at("a Bridge única", began + Duration::from_millis(3));
        startup.step_at("o log abriu", began + Duration::from_millis(12));
        assert_eq!(
            startup.waiting(),
            [
                "subida: a Bridge única (3 ms desde o começo)",
                "subida: o log abriu (12 ms desde o começo)",
            ]
        );
        let folder = std::env::temp_dir().join(format!("bridge-startup-{}", std::process::id()));
        let log = Arc::new(BridgeLog::new(
            Some(LogFile::new(folder.clone(), "bridge")),
            "/home/dev",
        ));
        startup.log_to(Arc::clone(&log));
        startup.step_at("o .setup acabou", began + Duration::from_millis(40));
        assert!(startup.waiting().is_empty());
        let written = std::fs::read_to_string(folder.join("bridge.log")).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&folder);
        let lines: Vec<&str> = written.lines().collect();
        assert_eq!(lines.len(), 3, "{written}");
        assert!(lines[0].ends_with("subida: a Bridge única (3 ms desde o começo)"));
        assert!(lines[1].ends_with("subida: o log abriu (12 ms desde o começo)"));
        assert!(lines[2].ends_with("subida: o .setup acabou (40 ms desde o começo)"));
        assert!(
            lines
                .iter()
                .all(|line| line.contains(" info ") && line.contains("app"))
        );
    }

    #[test]
    fn a_clock_that_looks_backwards_counts_as_zero() {
        let began = Instant::now() + Duration::from_secs(5);
        let startup = Startup::new(began);
        startup.step_at("cedo demais", began - Duration::from_secs(1));
        assert_eq!(
            startup.waiting(),
            ["subida: cedo demais (0 ms desde o começo)"]
        );
    }
}
