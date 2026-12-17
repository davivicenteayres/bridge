use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::file::{LogFile, stamp};
use super::{Area, BridgeLog, Level};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRun {
    pub pid: u32,
    pub started_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_by: Option<String>,
}

pub struct AppRunMarker {
    path: PathBuf,
}

impl AppRunMarker {
    pub fn new(folder: &Path) -> Self {
        Self {
            path: folder.join("aberta-tauri.json"),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn opened(&self, pid: u32, now: SystemTime) -> Option<String> {
        self.opened_after(pid, now).as_ref().map(previous_line)
    }

    pub fn opened_after(&self, pid: u32, now: SystemTime) -> Option<AppRun> {
        let previous = self.read();
        let since_epoch = now.duration_since(UNIX_EPOCH).unwrap_or_default();
        self.write(&AppRun {
            pid,
            started_at_ms: u64::try_from(since_epoch.as_millis()).unwrap_or(u64::MAX),
            closed_by: None,
        });
        previous
    }

    pub fn closing(&self, reason: &str) {
        if let Some(mut run) = self.read() {
            run.closed_by = Some(reason.to_owned());
            self.write(&run);
        }
    }

    pub fn closed(&self) {
        fs::remove_file(&self.path).ok();
    }

    pub fn read(&self) -> Option<AppRun> {
        serde_json::from_slice(&fs::read(&self.path).ok()?).ok()
    }

    fn write(&self, run: &AppRun) {
        let Ok(text) = serde_json::to_vec(run) else {
            return;
        };
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder).ok();
        }
        let partial = self.path.with_extension("json.parcial");
        if fs::write(&partial, text).is_ok() {
            fs::rename(&partial, &self.path).ok();
        }
    }
}

pub struct AppLog {
    log: Arc<BridgeLog>,
    marker: Option<AppRunMarker>,
    closing: Mutex<bool>,
}

impl AppLog {
    pub fn open(file: Option<LogFile>, home: &str, pid: u32, what: &str, now: SystemTime) -> Self {
        let marker = file.as_ref().map(|file| AppRunMarker::new(file.folder()));
        let log = Arc::new(BridgeLog::new(file, home));
        if let Some(previous) = marker
            .as_ref()
            .and_then(|marker| marker.opened_after(pid, now))
        {
            let level = if previous.closed_by.is_some() {
                Level::Info
            } else {
                Level::Error
            };
            log.write(level, Area::App, &previous_line(&previous));
        }
        log.write(
            Level::Info,
            Area::App,
            &format!("{what} abriu (pid {pid})."),
        );
        Self {
            log,
            marker,
            closing: Mutex::new(false),
        }
    }

    pub fn log(&self) -> Arc<BridgeLog> {
        Arc::clone(&self.log)
    }

    pub fn closing(&self, reason: &str, level: Level) -> bool {
        let mut closing = self.closing.lock().unwrap_or_else(PoisonError::into_inner);
        if *closing {
            return false;
        }
        *closing = true;
        self.log
            .write(level, Area::App, &format!("Fechando: {reason}."));
        if let Some(marker) = &self.marker {
            marker.closing(reason);
        }
        true
    }

    pub fn closed(&self) {
        self.log.write(Level::Info, Area::App, "Fechou.");
        if let Some(marker) = &self.marker {
            marker.closed();
        }
    }
}

pub fn previous_line(run: &AppRun) -> String {
    let since = stamp(UNIX_EPOCH + std::time::Duration::from_millis(run.started_at_ms));
    let pid = run.pid;
    match &run.closed_by {
        Some(by) => format!("A abertura anterior (pid {pid}, desde {since}) foi fechada por {by}."),
        None => format!(
            "A abertura anterior (pid {pid}, desde {since}) não fechou direito: nenhum fechamento registrado. Ela travou, foi morta à força, ou o computador desligou sem avisar."
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, UNIX_EPOCH};

    use super::{AppLog, AppRunMarker};
    use crate::log::{Level, LogFile};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    fn folder() -> PathBuf {
        std::env::temp_dir().join(format!(
            "kb-run-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ))
    }

    #[test]
    fn the_first_opening_has_nothing_to_say_about_a_previous_one() {
        let folder = folder();
        let marker = AppRunMarker::new(&folder);
        assert_eq!(
            marker.opened(100, UNIX_EPOCH + Duration::from_secs(60)),
            None
        );
        assert_eq!(marker.read().map(|run| run.pid), Some(100));
        fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn an_opening_that_closed_well_leaves_nothing_behind() {
        let folder = folder();
        let marker = AppRunMarker::new(&folder);
        marker.opened(100, UNIX_EPOCH);
        marker.closing("sair");
        marker.closed();
        assert!(!marker.path().exists());
        assert_eq!(marker.opened(200, UNIX_EPOCH), None);
        fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn the_next_opening_says_when_the_previous_one_never_closed() {
        let folder = folder();
        let marker = AppRunMarker::new(&folder);
        marker.opened(100, UNIX_EPOCH + Duration::from_millis(1_797_472_233_456));
        let line = AppRunMarker::new(&folder).opened(200, UNIX_EPOCH).unwrap();
        assert!(line.contains("pid 100"), "{line}");
        assert!(line.contains("desde 2026-12-17T01:50:33.456Z"), "{line}");
        assert!(line.contains("não fechou direito"), "{line}");
        assert_eq!(marker.read().map(|run| run.pid), Some(200));
        fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn the_next_opening_says_what_closed_the_previous_one_when_it_was_written() {
        let folder = folder();
        let marker = AppRunMarker::new(&folder);
        marker.opened(100, UNIX_EPOCH);
        marker.closing("pânico: índice fora do limite");
        let line = marker.opened(200, UNIX_EPOCH).unwrap();
        assert!(
            line.ends_with("foi fechada por pânico: índice fora do limite."),
            "{line}"
        );
        fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn a_broken_record_or_a_folder_that_cannot_exist_stops_nothing() {
        let folder = folder();
        let marker = AppRunMarker::new(&folder);
        fs::create_dir_all(&folder).unwrap();
        fs::write(marker.path(), "isto não é json").unwrap();
        assert_eq!(marker.opened(100, UNIX_EPOCH), None);
        marker.closing("sair");
        assert_eq!(
            marker.read().and_then(|run| run.closed_by).as_deref(),
            Some("sair")
        );
        fs::remove_dir_all(&folder).ok();

        let blocker = folder.with_extension("arquivo");
        fs::write(&blocker, "x").unwrap();
        let lost = AppRunMarker::new(&blocker.join("Logs"));
        assert_eq!(lost.opened(100, UNIX_EPOCH), None);
        lost.closing("sair");
        lost.closed();
        assert_eq!(lost.read(), None);
        fs::remove_file(blocker).ok();
    }

    fn lines(folder: &std::path::Path) -> Vec<String> {
        fs::read_to_string(folder.join("bridge.log"))
            .unwrap_or_default()
            .lines()
            .map(|line| {
                line.split_once(' ')
                    .map_or(line, |(_, rest)| rest)
                    .to_owned()
            })
            .collect()
    }

    #[test]
    fn an_opening_and_a_closing_are_written_and_the_first_reason_to_close_wins() {
        let folder = folder();
        let app = AppLog::open(
            Some(LogFile::new(&folder, "bridge")),
            "/Users/dev",
            100,
            "Bridge 0.1.0 no Mac",
            UNIX_EPOCH,
        );
        assert!(app.closing("sinal SIGTERM", Level::Info));
        assert!(!app.closing("sair", Level::Info));
        app.closed();
        assert_eq!(
            lines(&folder),
            [
                "info app: Bridge 0.1.0 no Mac abriu (pid 100).",
                "info app: Fechando: sinal SIGTERM.",
                "info app: Fechou.",
            ]
        );
        assert!(!AppRunMarker::new(&folder).path().exists());
        fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn the_next_opening_writes_how_the_previous_one_ended() {
        let folder = folder();
        let open = |pid: u32| {
            AppLog::open(
                Some(LogFile::new(&folder, "bridge")),
                "/Users/dev",
                pid,
                "Bridge",
                UNIX_EPOCH,
            )
        };
        drop(open(100));
        let second = open(200);
        second.closing("pânico: quebrou em src/main.rs:10", Level::Error);
        drop(second);
        drop(open(300));
        let lines = lines(&folder);
        assert_eq!(lines.len(), 6, "{lines:?}");
        assert!(
            lines[1].starts_with("error app: A abertura anterior (pid 100, "),
            "{lines:?}"
        );
        assert!(lines[1].contains("não fechou direito"), "{lines:?}");
        assert_eq!(
            lines[3],
            "error app: Fechando: pânico: quebrou em src/main.rs:10."
        );
        assert!(
            lines[4].starts_with("info app: A abertura anterior (pid 200, "),
            "{lines:?}"
        );
        assert!(
            lines[4].ends_with("foi fechada por pânico: quebrou em src/main.rs:10."),
            "{lines:?}"
        );
        fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn without_a_file_the_app_log_still_opens_and_closes() {
        let app = AppLog::open(None, "/Users/dev", 100, "Bridge", UNIX_EPOCH);
        assert!(app.log().file().is_none());
        assert!(app.closing("sair", Level::Info));
        app.closed();
    }
}
