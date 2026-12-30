use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use bridge_core::sessions::PersonStep;
use bridge_core::{
    ClaudeModels, Computer, DefaultFolder, ModelList, OpenedPresets, Preset, PresetStore,
    SettingsStore,
};

use super::Why;

pub struct Shelf {
    folder: PathBuf,
    presets: PresetStore,
    standard: DefaultFolder,
    mcp_config: Option<String>,
}

impl Shelf {
    pub fn new(data: &Path, computer: Computer, home: Option<String>) -> Self {
        let folder = data.join("KiwiBridge");
        let mcp_config = home
            .as_deref()
            .map(|home| Path::new(home).join(".claude").join("ccd-mcp.json"))
            .filter(|file| file.is_file())
            .map(|file| file.to_string_lossy().into_owned());
        Self {
            presets: PresetStore::new(folder.join("presets.json")),
            standard: DefaultFolder::at(folder.join("default-folder.json"), computer, home),
            mcp_config,
            folder,
        }
    }

    pub fn open_presets(&self) -> Result<Vec<Preset>, Why> {
        let all = self.presets.load().map_err(|_| Why::PresetsUnread)?;
        Ok(all
            .into_iter()
            .filter(|preset| preset.open_from_outside)
            .collect())
    }

    pub fn preset(&self, id: &str) -> Result<Preset, Why> {
        self.open_presets()?
            .into_iter()
            .find(|preset| preset.id == id)
            .ok_or(Why::PresetClosed)
    }

    pub fn any_preset(&self, id: &str) -> Result<Preset, Why> {
        let all = self.presets.load().map_err(|_| Why::PresetsUnread)?;
        let mut all = all.into_iter();
        all.find(|preset| preset.id == id).ok_or(Why::PresetClosed)
    }

    pub fn projects(&self) -> BTreeMap<String, String> {
        std::fs::read(self.folder.join("project-folders.json"))
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default()
    }

    pub fn folder_of(&self, project: Option<&str>) -> Result<String, Why> {
        let Some(project) = project else {
            return self.standard.ready().map_err(|_| Why::NoStandardFolder);
        };
        let folder = self.projects().remove(project).ok_or(Why::ProjectOutside)?;
        self.standard
            .refusal(&folder)
            .is_none()
            .then_some(folder)
            .ok_or(Why::ProjectOutside)
    }

    pub fn models(&self) -> ModelList {
        ClaudeModels::at(self.folder.join("models.json")).list()
    }

    pub fn accepted_steps(&self) -> HashSet<PersonStep> {
        SettingsStore::new(self.folder.join("settings.json"))
            .load()
            .map(|settings| settings.accepted_steps())
            .unwrap_or_default()
    }

    pub fn mcp_config(&self) -> Option<&str> {
        self.mcp_config.as_deref()
    }

    pub fn remember(&self, short_id: &str, preset: &str) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        OpenedPresets::at(self.folder.join("opened-presets.json")).remember(
            short_id,
            preset,
            now.as_secs_f64(),
        );
    }
}
