use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::sessions::PersonStep;
use crate::words::settings::settings_look;

pub const ACCEPTS_WARNINGS: &str = "aceitaAvisos";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(
        rename = "aceitaAvisos",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub accepts_warnings: Option<bool>,
    #[serde(
        rename = "abreComWindows",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub opens_with_windows: Option<bool>,
    #[serde(
        rename = "vidroDaJanela",
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::glass::lenient_glass"
    )]
    pub window_glass: Option<crate::glass::Glass>,
    #[serde(
        rename = "tamanhoDoTexto",
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::text_size::lenient_text_size"
    )]
    pub text_size: Option<crate::text_size::TextSize>,
    #[serde(
        rename = "movimento",
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::text_size::lenient_motion"
    )]
    pub motion: Option<crate::text_size::Motion>,
    #[serde(
        rename = "modoDaAparencia",
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::themes::lenient_mode"
    )]
    pub appearance_mode: Option<crate::themes::AppearanceMode>,
    #[serde(
        rename = "temaEscuro",
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::themes::lenient_theme_id"
    )]
    pub dark_theme: Option<String>,
    #[serde(
        rename = "temaClaro",
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::themes::lenient_theme_id"
    )]
    pub light_theme: Option<String>,
    #[serde(
        rename = "lingua",
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::language::lenient_language"
    )]
    pub language: Option<crate::language::LanguageChoice>,
}

impl Settings {
    pub fn opens_with_the_system(&self) -> bool {
        self.opens_with_windows == Some(true)
    }

    pub fn accepts_alone(&self) -> bool {
        self.accepts_warnings == Some(true)
    }

    pub fn accepted_steps(&self) -> HashSet<PersonStep> {
        if self.accepts_alone() {
            HashSet::from([PersonStep::TrustFolder, PersonStep::AcceptBypass])
        } else {
            HashSet::new()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsError {
    Unreadable(String),
    Unwritable(String),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(why) => f.write_str(&settings_look::unreadable(why)),
            Self::Unwritable(why) => f.write_str(&settings_look::unwritable(why)),
        }
    }
}

impl std::error::Error for SettingsError {}

pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> Result<Settings, SettingsError> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Settings::default());
            }
            Err(error) => return Err(SettingsError::Unreadable(error.to_string())),
        };
        serde_json::from_str(&text).map_err(|error| SettingsError::Unreadable(error.to_string()))
    }

    pub fn answered_for_demo(&self) -> Result<Settings, SettingsError> {
        let settings = self.load()?;
        if settings.accepts_warnings.is_some() {
            return Ok(settings);
        }
        self.set_accepts_warnings(false)
    }

    pub fn set_accepts_warnings(&self, on: bool) -> Result<Settings, SettingsError> {
        let mut settings = self.load()?;
        settings.accepts_warnings = Some(on);
        self.write(&settings)?;
        Ok(settings)
    }

    pub fn set_opens_with_windows(&self, on: bool) -> Result<Settings, SettingsError> {
        let mut settings = self.load()?;
        settings.opens_with_windows = Some(on);
        self.write(&settings)?;
        Ok(settings)
    }

    pub fn set_language(
        &self,
        language: crate::language::LanguageChoice,
    ) -> Result<Settings, SettingsError> {
        let mut settings = self.load()?;
        settings.language = Some(language);
        self.write(&settings)?;
        Ok(settings)
    }

    pub fn language_at_opening(&self) -> crate::language::LanguageChoice {
        let had = self.path.parent().is_some_and(crate::language::had_bridge);
        let first = crate::language::LanguageChoice::at_first(had);
        match self.load().map(|settings| settings.language) {
            Ok(Some(chosen)) => chosen,
            Ok(None) => self.set_language(first).map_or(first, |_| first),
            Err(_) => first,
        }
    }

    pub fn set_window_glass(&self, glass: crate::glass::Glass) -> Result<Settings, SettingsError> {
        let mut settings = self.load()?;
        settings.window_glass = Some(glass);
        self.write(&settings)?;
        Ok(settings)
    }

    pub fn set_text_size(
        &self,
        size: crate::text_size::TextSize,
    ) -> Result<Settings, SettingsError> {
        let mut settings = self.load()?;
        settings.text_size = Some(size);
        self.write(&settings)?;
        Ok(settings)
    }

    pub fn set_motion(&self, motion: crate::text_size::Motion) -> Result<Settings, SettingsError> {
        let mut settings = self.load()?;
        settings.motion = Some(motion);
        self.write(&settings)?;
        Ok(settings)
    }

    pub fn set_mode(&self, mode: crate::themes::AppearanceMode) -> Result<Settings, SettingsError> {
        let mut settings = self.load()?;
        settings.appearance_mode = Some(mode);
        self.write(&settings)?;
        Ok(settings)
    }

    pub fn set_theme(
        &self,
        side: crate::themes::ThemeSide,
        id: Option<String>,
    ) -> Result<Settings, SettingsError> {
        let mut settings = self.load()?;
        let id = id.filter(|id| crate::themes::is_theme_id(id));
        match side {
            crate::themes::ThemeSide::Dark => settings.dark_theme = id,
            crate::themes::ThemeSide::Light => settings.light_theme = id,
        }
        self.write(&settings)?;
        Ok(settings)
    }

    fn write(&self, settings: &Settings) -> Result<(), SettingsError> {
        let unwritable = |error: io::Error| SettingsError::Unwritable(error.to_string());
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder).map_err(unwritable)?;
        }
        let text = serde_json::to_string_pretty(settings)
            .map_err(|error| SettingsError::Unwritable(error.to_string()))?;
        let mut temporary = self.path.clone().into_os_string();
        temporary.push(format!(".{}.{}.tmp", std::process::id(), next_write()));
        fs::write(&temporary, text).map_err(unwritable)?;
        fs::rename(&temporary, &self.path).map_err(unwritable)
    }
}

fn next_write() -> u64 {
    static WRITES: AtomicU64 = AtomicU64::new(0);
    WRITES.fetch_add(1, Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "bridge-settings-{name}-{}-{}",
                std::process::id(),
                next_write()
            ));
            Self(path)
        }

        fn store(&self) -> SettingsStore {
            SettingsStore::new(self.0.join("KiwiBridge").join("settings.json"))
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_new_bridge_follows_the_system_and_an_old_one_stays_in_portuguese()
    -> Result<(), SettingsError> {
        use crate::language::LanguageChoice;
        let folders = (Folder::new("language-new"), Folder::new("language-old"));
        let (new, old) = (folders.0.store(), folders.1.store());
        old.set_accepts_warnings(true)?;
        for _ in 0..2 {
            assert_eq!(new.language_at_opening(), LanguageChoice::System);
            assert_eq!(old.language_at_opening(), LanguageChoice::Pt);
        }
        assert_eq!(old.load()?.accepts_warnings, Some(true));
        old.set_language(LanguageChoice::En)?;
        assert_eq!(old.language_at_opening(), LanguageChoice::En);
        Ok(())
    }

    #[test]
    fn an_odd_language_is_none() -> Result<(), serde_json::Error> {
        for odd in [
            r#"{"lingua":"fr"}"#,
            r#"{"lingua":3}"#,
            r#"{"lingua":null}"#,
        ] {
            assert_eq!(serde_json::from_str::<Settings>(odd)?.language, None);
        }
        let text = r#"{"lingua":"system"}"#;
        assert_eq!(
            serde_json::to_string(&serde_json::from_str::<Settings>(text)?)?,
            text
        );
        Ok(())
    }

    #[test]
    fn the_window_glass_is_kept_and_an_unknown_one_means_as_today() -> Result<(), serde_json::Error>
    {
        let chosen: Settings =
            serde_json::from_str(r#"{"aceitaAvisos":true,"vidroDaJanela":"mica"}"#)?;
        assert_eq!(chosen.window_glass, Some(crate::glass::Glass::Mica));
        assert_eq!(
            serde_json::to_string(&chosen)?,
            r#"{"aceitaAvisos":true,"vidroDaJanela":"mica"}"#
        );
        let unknown: Settings =
            serde_json::from_str(r#"{"aceitaAvisos":true,"vidroDaJanela":"blur"}"#)?;
        assert_eq!(unknown.window_glass, None);
        assert_eq!(unknown.accepts_warnings, Some(true));
        for odd in [
            r#"{"vidroDaJanela":null}"#,
            r#"{"vidroDaJanela":3}"#,
            r#"{"vidroDaJanela":{"a":1}}"#,
        ] {
            let odd: Settings = serde_json::from_str(odd)?;
            assert_eq!(odd.window_glass, None);
        }
        assert_eq!(Settings::default().window_glass, None);
        Ok(())
    }

    #[test]
    fn the_text_size_and_the_motion_are_kept_and_an_odd_one_means_the_default()
    -> Result<(), serde_json::Error> {
        let text = r#"{"vidroDaJanela":"mica","tamanhoDoTexto":"maior","movimento":"reduzido"}"#;
        let chosen: Settings = serde_json::from_str(text)?;
        assert_eq!(chosen.text_size, Some(crate::text_size::TextSize::Maior));
        assert_eq!(chosen.motion, Some(crate::text_size::Motion::Reduzido));
        assert_eq!(serde_json::to_string(&chosen)?, text);
        for odd in [
            r#"{"tamanhoDoTexto":"Maior","movimento":"reduced"}"#,
            r#"{"tamanhoDoTexto":1.27,"movimento":true}"#,
            r#"{"tamanhoDoTexto":null,"movimento":{"a":1}}"#,
            r#"{"tamanhoDoTexto":"padrão","movimento":""}"#,
        ] {
            let odd: Settings = serde_json::from_str(odd)?;
            assert_eq!(odd.text_size, None);
            assert_eq!(odd.motion, None);
        }
        assert_eq!(Settings::default().text_size, None);
        assert_eq!(Settings::default().motion, None);
        Ok(())
    }

    #[test]
    fn the_themes_are_kept_and_an_odd_one_means_the_bridge_look() -> Result<(), serde_json::Error> {
        let text = r#"{"modoDaAparencia":"escuro","temaEscuro":"channels-dark","temaClaro":"alpine-milk"}"#;
        let chosen: Settings = serde_json::from_str(text)?;
        assert_eq!(
            chosen.appearance_mode,
            Some(crate::themes::AppearanceMode::Escuro)
        );
        assert_eq!(chosen.dark_theme.as_deref(), Some("channels-dark"));
        assert_eq!(chosen.light_theme.as_deref(), Some("alpine-milk"));
        assert_eq!(serde_json::to_string(&chosen)?, text);
        for odd in [
            r#"{"modoDaAparencia":"auto","temaEscuro":"Channels-Dark"}"#,
            r#"{"modoDaAparencia":1,"temaEscuro":"../x","temaClaro":null}"#,
            r#"{"temaEscuro":"dark;color:red","temaClaro":{"a":1}}"#,
        ] {
            let odd: Settings = serde_json::from_str(odd)?;
            assert_eq!(odd.appearance_mode, None);
            assert_eq!(odd.dark_theme, None);
            assert_eq!(odd.light_theme, None);
        }
        Ok(())
    }

    #[test]
    fn the_text_size_and_the_motion_are_saved_without_touching_the_rest()
    -> Result<(), SettingsError> {
        let folder = Folder::new("text-size");
        let store = folder.store();
        store.set_window_glass(crate::glass::Glass::Acrylic)?;
        store.set_text_size(crate::text_size::TextSize::Grande)?;
        let saved = store.set_motion(crate::text_size::Motion::Reduzido)?;
        assert_eq!(saved.text_size, Some(crate::text_size::TextSize::Grande));
        assert_eq!(saved.motion, Some(crate::text_size::Motion::Reduzido));
        assert_eq!(saved.window_glass, Some(crate::glass::Glass::Acrylic));
        let loaded = store.load()?;
        assert_eq!(loaded, saved);
        Ok(())
    }

    #[test]
    fn a_theme_is_saved_on_its_side_and_an_odd_id_clears_it() -> Result<(), SettingsError> {
        let folder = Folder::new("themes");
        let store = folder.store();
        store.set_window_glass(crate::glass::Glass::Mica)?;
        let saved = store.set_theme(
            crate::themes::ThemeSide::Dark,
            Some("channels-dark".to_owned()),
        )?;
        assert_eq!(saved.dark_theme.as_deref(), Some("channels-dark"));
        assert_eq!(saved.window_glass, Some(crate::glass::Glass::Mica));
        let cleared = store.set_theme(crate::themes::ThemeSide::Dark, Some("../x".to_owned()))?;
        assert_eq!(cleared.dark_theme, None);
        assert_eq!(store.load()?.dark_theme, None);
        let moded = store.set_mode(crate::themes::AppearanceMode::Claro)?;
        assert_eq!(
            moded.appearance_mode,
            Some(crate::themes::AppearanceMode::Claro)
        );
        assert_eq!(moded.window_glass, Some(crate::glass::Glass::Mica));
        Ok(())
    }

    #[test]
    fn nothing_saved_means_the_question_was_never_answered() -> Result<(), SettingsError> {
        let folder = Folder::new("empty");
        let settings = folder.store().load()?;
        assert_eq!(settings.accepts_warnings, None);
        assert!(!settings.accepts_alone());
        assert!(settings.accepted_steps().is_empty());
        Ok(())
    }

    #[test]
    fn the_answer_is_kept_under_the_mac_key() -> Result<(), Box<dyn std::error::Error>> {
        let folder = Folder::new("answer");
        let store = folder.store();
        let yes = store.set_accepts_warnings(true)?;
        assert!(yes.accepts_alone());
        assert_eq!(
            yes.accepted_steps(),
            HashSet::from([PersonStep::TrustFolder, PersonStep::AcceptBypass])
        );
        let text = fs::read_to_string(store.path())?;
        assert!(text.contains("\"aceitaAvisos\": true"), "{text}");
        assert_eq!(store.load()?.accepts_warnings, Some(true));
        let no = store.set_accepts_warnings(false)?;
        assert_eq!(no.accepts_warnings, Some(false));
        assert!(no.accepted_steps().is_empty());
        assert_eq!(store.load()?.accepts_warnings, Some(false));
        Ok(())
    }

    #[test]
    fn a_key_this_bridge_does_not_know_is_unreadable_and_never_overwritten()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = Folder::new("unknown");
        let store = folder.store();
        if let Some(parent) = store.path().parent() {
            fs::create_dir_all(parent)?;
        }
        let newer = r#"{"aceitaAvisos":false,"eloComMac":true}"#;
        fs::write(store.path(), newer)?;
        assert!(matches!(store.load(), Err(SettingsError::Unreadable(_))));
        assert!(matches!(
            store.set_accepts_warnings(true),
            Err(SettingsError::Unreadable(_))
        ));
        assert_eq!(fs::read_to_string(store.path())?, newer);
        Ok(())
    }

    #[test]
    fn a_broken_file_is_said_and_never_overwritten() -> Result<(), Box<dyn std::error::Error>> {
        let folder = Folder::new("broken");
        let store = folder.store();
        if let Some(parent) = store.path().parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(store.path(), "{not json")?;
        assert!(matches!(store.load(), Err(SettingsError::Unreadable(_))));
        assert!(matches!(
            store.set_accepts_warnings(true),
            Err(SettingsError::Unreadable(_))
        ));
        assert_eq!(fs::read_to_string(store.path())?, "{not json");
        Ok(())
    }

    #[test]
    fn opening_with_windows_starts_off_and_is_kept_beside_the_other_answer()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = Folder::new("abre");
        let store = folder.store();
        assert_eq!(store.load()?.opens_with_windows, None);
        assert!(!store.load()?.opens_with_the_system());
        store.set_accepts_warnings(true)?;
        let on = store.set_opens_with_windows(true)?;
        assert!(on.opens_with_the_system());
        assert_eq!(on.accepts_warnings, Some(true));
        let text = fs::read_to_string(store.path())?;
        assert!(text.contains("\"abreComWindows\": true"), "{text}");
        assert!(!store.set_opens_with_windows(false)?.opens_with_the_system());
        Ok(())
    }

    #[test]
    fn a_value_of_the_wrong_type_is_unreadable() -> Result<(), Box<dyn std::error::Error>> {
        let folder = Folder::new("type");
        let store = folder.store();
        if let Some(parent) = store.path().parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(store.path(), r#"{"aceitaAvisos":"sim"}"#)?;
        assert!(matches!(store.load(), Err(SettingsError::Unreadable(_))));
        Ok(())
    }

    #[test]
    fn the_demo_starts_answered_with_no_and_keeps_an_answer_already_there()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = Folder::new("demo");
        let store = folder.store();
        assert_eq!(store.answered_for_demo()?.accepts_warnings, Some(false));
        store.set_accepts_warnings(true)?;
        assert_eq!(store.answered_for_demo()?.accepts_warnings, Some(true));
        Ok(())
    }
}

#[cfg(test)]
mod kept_by_earlier {
    use super::*;
    use crate::frozen;
    use crate::glass::Glass;
    use crate::text_size::{Motion, TextSize};
    use crate::themes::AppearanceMode;

    #[test]
    fn the_settings_kept_by_every_earlier_bridge_still_read() {
        let now = Settings {
            accepts_warnings: Some(true),
            opens_with_windows: Some(true),
            window_glass: Some(Glass::Mica),
            text_size: serde_json::from_value("maximo".into()).unwrap(),
            motion: serde_json::from_value("reduzido".into()).unwrap(),
            appearance_mode: serde_json::from_value("sistema".into()).unwrap(),
            dark_theme: Some("nocturne-rose".to_owned()),
            light_theme: Some("sunlit-parchment".to_owned()),
            language: None,
        };
        frozen::still_reads("settings", &now);
        let words = [
            ("glass", frozen::words::<Glass>()),
            ("textSize", frozen::words::<TextSize>()),
            ("motion", frozen::words::<Motion>()),
            ("mode", frozen::words::<AppearanceMode>()),
        ];
        frozen::still_says("settings-words", &words);
    }
}
