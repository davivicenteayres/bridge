use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bridge_core::log::place::{open_outcome, open_request, shown_folder};
use bridge_core::log::{self, Area, BridgeLog, Level, LoggingRunner, PageFont, page_font_line};
use bridge_core::words::settings::settings_windows;
use bridge_core::{CommandRunner, Computer, ProcessRunner};
use tauri::State;

pub struct LogPlace {
    log: Arc<BridgeLog>,
    shown: Option<String>,
    runner: Option<Arc<dyn CommandRunner>>,
}

impl LogPlace {
    pub fn new(log: Arc<BridgeLog>, home: &str, demo: bool) -> Self {
        let local = std::env::var("LOCALAPPDATA").ok();
        let shown = log
            .file()
            .map(|file| shown_folder(Computer::current(), file.folder(), local.as_deref(), home));
        let runner: Option<Arc<dyn CommandRunner>> = if demo {
            None
        } else {
            Some(Arc::new(LoggingRunner::new(
                ProcessRunner,
                Arc::clone(&log),
            )))
        };
        Self { log, shown, runner }
    }
}

#[derive(Default)]
pub struct FontSaid(AtomicBool);

#[tauri::command]
pub fn page_font(said: State<'_, FontSaid>, font: PageFont) {
    if !said.0.swap(true, Ordering::Relaxed) {
        log::write(Level::Info, Area::App, page_font_line(font));
    }
}

#[derive(Default)]
pub struct ThemeSaid(AtomicBool);

#[tauri::command]
pub fn page_theme(said: State<'_, ThemeSaid>, theme: Option<String>) {
    if !said.0.swap(true, Ordering::Relaxed) {
        let book = bridge_core::themes::ThemeBook::bundled();
        log::write(
            Level::Info,
            Area::App,
            &bridge_core::themes::first_paint_line(&book, theme.as_deref()),
        );
    }
}

#[derive(Default)]
pub struct TextSaid(AtomicBool);

#[tauri::command]
pub fn page_text(said: State<'_, TextSaid>, scale: f64, motion: Option<String>) {
    if !said.0.swap(true, Ordering::Relaxed) {
        log::write(
            Level::Info,
            Area::App,
            &bridge_core::themes::first_text_line(scale, motion.as_deref()),
        );
    }
}

#[tauri::command]
pub fn log_folder(place: State<'_, LogPlace>) -> Option<String> {
    place.shown.clone()
}

#[tauri::command]
pub async fn open_log(place: State<'_, LogPlace>) -> Result<(), String> {
    let Some(file) = place.log.file() else {
        return Err(settings_windows::no_log().to_owned());
    };
    let Some(runner) = &place.runner else {
        return Ok(());
    };
    std::fs::create_dir_all(file.folder()).map_err(|error| {
        log::write(
            Level::Error,
            Area::App,
            &format!("Não deu pra criar a pasta do log: {error}"),
        );
        settings_windows::log_not_made().to_owned()
    })?;
    let computer = Computer::current();
    let root = std::env::var("SystemRoot").ok();
    let request = open_request(computer, file, root.as_deref())?;
    let result = runner.run(request).await;
    open_outcome(computer, &result)
}
