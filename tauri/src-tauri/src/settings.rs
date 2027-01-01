use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use bridge_core::autostart::Autostart;
use bridge_core::language::{self, Language, LanguageChoice};
use bridge_core::log::{BridgeLog, LoggingRunner};
use bridge_core::sessions::PersonStep;
use bridge_core::text_size::{Motion, TextSize};
use bridge_core::themes::{AppearanceMode, PaintedSides, ThemeBook, ThemeSide};
use bridge_core::{CommandRunner, Computer, ProcessRunner, Settings, SettingsStore};
use tauri::{AppHandle, State};

pub struct SettingsFile(Mutex<SettingsStore>);

pub struct FirstLook {
    pub side: Option<ThemeSide>,
    pub sides: PaintedSides,
}

impl SettingsFile {
    pub fn at(data_dir: PathBuf) -> Self {
        Self(Mutex::new(SettingsStore::new(
            data_dir.join("KiwiBridge").join("settings.json"),
        )))
    }

    pub fn for_demo(data_dir: PathBuf, ask: bool) -> Self {
        let file = Self::at(data_dir);
        if !ask && let Err(error) = file.store().answered_for_demo() {
            // The demo folder is temporary; if it cannot be written, the screen just asks the question it would have skipped.
            drop(error);
        }
        file
    }

    fn store(&self) -> MutexGuard<'_, SettingsStore> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn speaks_at_opening(&self, demo: bool) {
        let told = std::env::var(language::TOLD_IN).ok();
        let speaks = if demo {
            bridge_core::demo::demo_language(std::env::args()).unwrap_or(Language::Pt)
        } else if let Some(told) = told.as_deref().and_then(Language::of) {
            told
        } else {
            self.store()
                .language_at_opening()
                .speaks(&preferred_languages())
        };
        language::speak(speaks);
        bridge_core::log::write(
            bridge_core::log::Level::Info,
            bridge_core::log::Area::App,
            &format!("{}={}", language::TOLD_IN, speaks.code()),
        );
    }

    pub fn window_glass(&self) -> Option<bridge_core::glass::Glass> {
        self.store()
            .load()
            .ok()
            .and_then(|settings| settings.window_glass)
    }

    pub fn set_window_glass(&self, glass: bridge_core::glass::Glass) -> Result<Settings, String> {
        self.store()
            .set_window_glass(glass)
            .map_err(|e| e.to_string())
    }

    pub fn first_look(&self, book: &ThemeBook) -> FirstLook {
        let settings = self.store().load().unwrap_or_default();
        FirstLook {
            side: settings
                .appearance_mode
                .and_then(AppearanceMode::forced_side),
            sides: PaintedSides::chosen(
                book,
                settings.dark_theme.as_deref(),
                settings.light_theme.as_deref(),
            )
            .with_text(settings.text_size, settings.motion),
        }
    }

    pub fn set_text_size(&self, size: TextSize) -> Result<Settings, String> {
        self.store().set_text_size(size).map_err(|e| e.to_string())
    }

    pub fn set_motion(&self, motion: Motion) -> Result<Settings, String> {
        self.store().set_motion(motion).map_err(|e| e.to_string())
    }

    pub fn set_theme(&self, side: ThemeSide, id: String) -> Result<Settings, String> {
        self.choose_theme(side, Some(id))
    }

    pub fn choose_theme(&self, side: ThemeSide, id: Option<String>) -> Result<Settings, String> {
        let started = std::time::Instant::now();
        let saved = self.store().set_theme(side, id).map_err(|e| e.to_string());
        bridge_core::log::write(
            bridge_core::log::Level::Info,
            bridge_core::log::Area::App,
            &format!("Guardar o tema levou {} ms.", started.elapsed().as_millis()),
        );
        saved
    }

    pub fn set_mode(&self, mode: AppearanceMode) -> Result<Settings, String> {
        self.store().set_mode(mode).map_err(|e| e.to_string())
    }

    pub fn load(&self) -> Result<Settings, String> {
        self.store().load().map_err(|e| e.to_string())
    }

    pub fn accepted_steps(&self) -> HashSet<PersonStep> {
        self.store()
            .load()
            .map(|settings| settings.accepted_steps())
            .unwrap_or_default()
    }
}

#[tauri::command]
pub fn read_settings(settings: State<'_, SettingsFile>) -> Result<Settings, String> {
    settings.store().load().map_err(|e| e.to_string())
}

pub fn speaks_before_the_window(demo: bool) {
    if let Some(data) = std::env::var_os("APPDATA") {
        SettingsFile::at(data.into()).speaks_at_opening(demo);
    }
}

fn preferred_languages() -> Vec<String> {
    #[cfg(windows)]
    let all = bridge_win_sys::preferred_languages();
    #[cfg(not(windows))]
    let all = std::env::var("LANG").into_iter().collect();
    all
}

#[tauri::command]
pub fn choose_language(
    app: AppHandle,
    settings: State<'_, SettingsFile>,
    word: String,
) -> Result<&'static str, String> {
    let Some(choice) = LanguageChoice::from_word(&word) else {
        return Err(word);
    };
    settings
        .store()
        .set_language(choice)
        .map_err(|e| e.to_string())?;
    language::speak(choice.speaks(&preferred_languages()));
    crate::tray::refresh_mode(&app);
    crate::tray::refresh_others_soon(&app);
    Ok(language::now().code())
}

#[tauri::command]
pub fn set_accepts_warnings(
    settings: State<'_, SettingsFile>,
    on: bool,
) -> Result<Settings, String> {
    settings
        .store()
        .set_accepts_warnings(on)
        .map_err(|e| e.to_string())
}

pub struct OpensWithWindows(Autostart);

impl OpensWithWindows {
    pub fn new(log: Arc<BridgeLog>, demo: bool) -> Self {
        let computer = Computer::current();
        if demo {
            return Self(Autostart::for_demo(computer));
        }
        let runner: Arc<dyn CommandRunner> = Arc::new(LoggingRunner::new(ProcessRunner, log));
        let executable = std::env::current_exe()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_default();
        Self(Autostart::new(
            computer,
            runner,
            executable,
            std::env::var("SystemRoot").ok(),
        ))
    }

    pub async fn turn_off(&self) -> Result<(), String> {
        if self.0.available() {
            self.0.set(false).await
        } else {
            Ok(())
        }
    }
}

#[tauri::command]
pub async fn set_opens_with_windows(
    autostart: State<'_, OpensWithWindows>,
    settings: State<'_, SettingsFile>,
    on: bool,
) -> Result<Settings, String> {
    autostart.0.set(on).await?;
    settings
        .store()
        .set_opens_with_windows(on)
        .map_err(|e| e.to_string())
}
