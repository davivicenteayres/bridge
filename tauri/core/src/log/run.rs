use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::file::stamp;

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
        let previous = self.read();
        let since_epoch = now.duration_since(UNIX_EPOCH).unwrap_or_default();
        self.write(&AppRun {
            pid,
            started_at_ms: u64::try_from(since_epoch.as_millis()).unwrap_or(u64::MAX),
            closed_by: None,
        });
        previous.as_ref().map(previous_line)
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

    use super::AppRunMarker;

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
}
