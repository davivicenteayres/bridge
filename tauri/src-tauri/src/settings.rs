use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use bridge_core::{Settings, SettingsStore};
use tauri::State;

pub struct SettingsFile(Mutex<SettingsStore>);

impl SettingsFile {
    pub fn at(data_dir: PathBuf) -> Self {
        Self(Mutex::new(SettingsStore::new(
            data_dir.join("KiwiBridge").join("settings.json"),
        )))
    }

    fn store(&self) -> MutexGuard<'_, SettingsStore> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[tauri::command]
pub fn read_settings(settings: State<'_, SettingsFile>) -> Result<Settings, String> {
    settings.store().load().map_err(|e| e.to_string())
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
