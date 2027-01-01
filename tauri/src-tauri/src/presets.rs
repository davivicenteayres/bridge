use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use bridge_core::words::presets::preset_problems;
use bridge_core::{AgentRole, ClaudeModels, Preset, PresetChoices, PresetStore};
use tauri::State;

use crate::agents::Agents;

pub struct Presets(Mutex<PresetStore>);

impl Presets {
    pub fn at(data_dir: PathBuf) -> Self {
        Self(Mutex::new(PresetStore::new(
            data_dir.join("KiwiBridge").join("presets.json"),
        )))
    }

    fn store(&self) -> MutexGuard<'_, PresetStore> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn find(&self, id: &str) -> Result<Preset, String> {
        self.store()
            .load()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|preset| preset.id == id)
            .ok_or_else(|| preset_problems::not_found(id))
    }

    pub fn role(&self, id: &str) -> Option<AgentRole> {
        let role = self.find(id).ok()?.role?;
        AgentRole::from_key(&role)
    }
}

#[tauri::command]
pub fn preset_choices(models: State<'_, ClaudeModels>) -> PresetChoices {
    PresetChoices::with(&models.list())
}

#[tauri::command]
pub async fn renew_models(
    agents: State<'_, Agents>,
    models: State<'_, ClaudeModels>,
) -> Result<PresetChoices, String> {
    let list = models.refresh(agents.sessions(), Instant::now()).await;
    Ok(PresetChoices::with(&list))
}

#[tauri::command]
pub fn list_presets(presets: State<'_, Presets>) -> Result<Vec<Preset>, String> {
    presets.store().load().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_preset(presets: State<'_, Presets>, preset: Preset) -> Result<Vec<Preset>, String> {
    presets.store().save(&preset).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_preset(presets: State<'_, Presets>, name: String) -> Result<Preset, String> {
    presets.store().create(&name).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn duplicate_preset(presets: State<'_, Presets>, id: String) -> Result<Preset, String> {
    presets.store().duplicate(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reset_preset(presets: State<'_, Presets>, id: String) -> Result<Vec<Preset>, String> {
    presets.store().reset(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_preset(presets: State<'_, Presets>, id: String) -> Result<Vec<Preset>, String> {
    presets.store().delete(&id).map_err(|e| e.to_string())
}
