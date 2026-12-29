use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::file::{LogFile, stamp};
use super::{Area, BridgeLog, Level};
use crate::computer::Computer;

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
    opened_by: AtomicU32,
}

impl AppRunMarker {
    pub fn new(folder: &Path) -> Self {
        Self {
            path: folder.join("aberta-tauri.json"),
            opened_by: AtomicU32::new(0),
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
        self.opened_by.store(pid, Ordering::SeqCst);
        let since_epoch = now.duration_since(UNIX_EPOCH).unwrap_or_default();
        self.write(&AppRun {
            pid,
            started_at_ms: u64::try_from(since_epoch.as_millis()).unwrap_or(u64::MAX),
            closed_by: None,
        });
        previous
    }

    pub fn closing(&self, reason: &str) {
        if let Some(mut run) = self.own_run() {
            run.closed_by = Some(reason.to_owned());
            self.write(&run);
        }
    }

    pub fn closed(&self) {
        if self.own_run().is_some() {
            fs::remove_file(&self.path).ok();
        }
    }

    fn own_run(&self) -> Option<AppRun> {
        let pid = self.opened_by.load(Ordering::SeqCst);
        self.read().filter(|run| run.pid == pid)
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
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let written = options
            .open(&partial)
            .and_then(|mut file| file.write_all(&text));
        if written.is_ok() {
            fs::rename(&partial, &self.path).ok();
        }
    }
}

pub struct AppLog {
    log: Arc<BridgeLog>,
    marker: Option<AppRunMarker>,
    closing: Mutex<Option<Instant>>,
}

impl AppLog {
    pub fn open(file: Option<LogFile>, home: &str, pid: u32, what: &str, now: SystemTime) -> Self {
        let marker = file.as_ref().map(|file| AppRunMarker::new(file.folder()));
        let log = Arc::new(BridgeLog::new(file, home));
        if let Some(previous) = marker
            .as_ref()
            .and_then(|marker| marker.opened_after(pid, now))
        {
            log.write(Level::Error, Area::App, &previous_line(&previous));
        }
        log.write(
            Level::Info,
            Area::App,
            &format!("{what} abriu (pid {pid})."),
        );
        Self {
            log,
            marker,
            closing: Mutex::new(None),
        }
    }

    pub fn log(&self) -> Arc<BridgeLog> {
        Arc::clone(&self.log)
    }

    pub fn closing(&self, reason: &str, level: Level) -> bool {
        let mut closing = self.closing.lock().unwrap_or_else(PoisonError::into_inner);
        if closing.is_some() {
            return false;
        }
        *closing = Some(Instant::now());
        let reason = self.log.clean(reason);
        self.log
            .write(level, Area::App, &format!("Fechando: {reason}."));
        if let Some(marker) = &self.marker {
            marker.closing(&reason);
        }
        true
    }

    pub fn panicked(&self, what: &str) {
        let what = self.log.clean(what);
        self.log
            .try_write(Level::Error, Area::App, &format!("Pânico: {what}"));
        if let Some(marker) = &self.marker {
            marker.closing(&format!("pânico: {what}"));
        }
    }

    pub fn release(&self) {
        self.log.release();
    }

    pub fn closed(&self) {
        let asked = *self.closing.lock().unwrap_or_else(PoisonError::into_inner);
        let line = asked.map_or_else(
            || "Fechou.".to_owned(),
            |asked| format!("Fechou em {} ms.", asked.elapsed().as_millis()),
        );
        self.log.write(Level::Info, Area::App, &line);
        if let Some(marker) = &self.marker {
            marker.closed();
        }
    }
}

pub const fn exit_reason(computer: Computer, asked: bool) -> &'static str {
    match (asked, computer) {
        (true, _) => "sair",
        (false, Computer::Windows) => {
            "o Windows está desligando ou saindo da conta, ou um instalador pediu pra fechar"
        }
        (false, Computer::Mac) => "sair pelo menu, ou o Mac está desligando ou saindo da conta",
    }
}

pub fn previous_line(run: &AppRun) -> String {
    let since = stamp(UNIX_EPOCH + std::time::Duration::from_millis(run.started_at_ms));
    let pid = run.pid;
    match &run.closed_by {
        Some(by) => format!(
            "A abertura anterior (pid {pid}, desde {since}) não terminou de fechar. O último registro dela: {by}."
        ),
        None => format!(
            "A abertura anterior (pid {pid}, desde {since}) não fechou direito: nenhum fechamento registrado. Ela travou, foi morta à força, o computador desligou sem avisar, ou ela ainda está aberta."
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, UNIX_EPOCH};

    use super::{AppLog, AppRunMarker, exit_reason};
    use crate::computer::Computer;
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

    #[cfg(unix)]
    #[test]
    fn the_record_is_only_for_the_person_like_the_log() {
        use std::os::unix::fs::PermissionsExt;

        let folder = folder();
        let marker = AppRunMarker::new(&folder);
        marker.opened(100, UNIX_EPOCH);
        marker.closing("pânico: quebrou");
        let mode = fs::metadata(marker.path()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn an_opening_that_ends_late_leaves_the_record_of_the_next_one_alone() {
        let folder = folder();
        let first = AppRunMarker::new(&folder);
        first.opened(100, UNIX_EPOCH);
        let second = AppRunMarker::new(&folder);
        second.opened(200, UNIX_EPOCH);
        first.closing("sair");
        first.closed();
        let run = second.read();
        assert_eq!(run.as_ref().map(|run| run.pid), Some(200));
        assert_eq!(run.and_then(|run| run.closed_by), None);
        second.closing("sair");
        second.closed();
        assert!(!second.path().exists());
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
            line.ends_with("O último registro dela: pânico: índice fora do limite."),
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
        let lines = lines(&folder);
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert_eq!(lines[0], "info app: Bridge 0.1.0 no Mac abriu (pid 100).");
        assert_eq!(lines[1], "info app: Fechando: sinal SIGTERM.");
        let took = lines[2]
            .strip_prefix("info app: Fechou em ")
            .and_then(|rest| rest.strip_suffix(" ms."));
        assert!(
            took.is_some_and(|ms| ms.parse::<u64>().is_ok()),
            "{lines:?}"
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
        second.panicked("quebrou em /Users/dev/code/src/main.rs:10:\nsem índice");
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
            "error app: Pânico: quebrou em ~/code/src/main.rs:10: sem índice"
        );
        assert!(
            lines[4].starts_with("error app: A abertura anterior (pid 200, "),
            "{lines:?}"
        );
        assert!(
            lines[4].ends_with(
                "O último registro dela: pânico: quebrou em ~/code/src/main.rs:10: sem índice."
            ),
            "{lines:?}"
        );
        let record = fs::read_to_string(AppRunMarker::new(&folder).path()).unwrap();
        assert!(!record.contains("/Users/dev"), "{record}");
        fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn a_panic_the_app_survives_does_not_become_the_reason_it_closed() {
        let folder = folder();
        let app = AppLog::open(
            Some(LogFile::new(&folder, "bridge")),
            "/Users/dev",
            100,
            "Bridge",
            UNIX_EPOCH,
        );
        app.panicked("uma tarefa quebrou");
        assert!(app.closing(exit_reason(Computer::Mac, true), Level::Info));
        app.closed();
        let lines = lines(&folder);
        assert_eq!(lines[1], "error app: Pânico: uma tarefa quebrou");
        assert_eq!(lines[2], "info app: Fechando: sair.");
        assert!(!AppRunMarker::new(&folder).path().exists());
        fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn a_panic_while_the_log_file_is_busy_does_not_hang_and_still_leaves_its_record() {
        let folder = folder();
        let app = AppLog::open(
            Some(LogFile::new(&folder, "bridge")),
            "/Users/dev",
            100,
            "Bridge",
            UNIX_EPOCH,
        );
        let log = app.log();
        let Some(file) = log.file() else {
            return;
        };
        file.while_held(|| app.panicked("quebrou no meio de uma linha"));
        assert_eq!(lines(&folder), ["info app: Bridge abriu (pid 100)."]);
        assert_eq!(
            AppRunMarker::new(&folder)
                .read()
                .and_then(|run| run.closed_by),
            Some("pânico: quebrou no meio de uma linha".to_owned())
        );
        fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn after_the_app_closed_and_released_the_log_nothing_brings_its_folder_back() {
        let folder = folder();
        let app = AppLog::open(
            Some(LogFile::new(&folder, "bridge")),
            "/Users/dev",
            100,
            "Bridge (demonstração)",
            UNIX_EPOCH,
        );
        app.closing("sair", Level::Info);
        app.closed();
        app.release();
        fs::remove_dir_all(&folder).unwrap();
        app.panicked("um pânico atrasado");
        app.log()
            .write(Level::Error, crate::log::Area::App, "uma linha atrasada");
        app.closing("de novo", Level::Info);
        assert!(!folder.exists());
    }

    #[test]
    fn an_exit_nobody_asked_for_is_the_computer_shutting_down() {
        assert_eq!(exit_reason(Computer::Windows, true), "sair");
        assert_eq!(exit_reason(Computer::Mac, true), "sair");
        assert!(exit_reason(Computer::Windows, false).starts_with("o Windows está desligando"));
        assert!(exit_reason(Computer::Mac, false).contains("o Mac está desligando"));
    }

    #[test]
    fn without_a_file_the_app_log_still_opens_and_closes() {
        let app = AppLog::open(None, "/Users/dev", 100, "Bridge", UNIX_EPOCH);
        assert!(app.log().file().is_none());
        assert!(app.closing("sair", Level::Info));
        app.closed();
    }
}
