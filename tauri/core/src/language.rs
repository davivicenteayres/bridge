use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Deserializer, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Pt,
    En,
}

pub const SYSTEM: &str = "system";
pub const TOLD_IN: &str = "BRIDGE_LANGUAGE";

static SPEAKS_ENGLISH: AtomicBool = AtomicBool::new(false);

impl Language {
    #[must_use]
    pub fn of(tag: &str) -> Option<Self> {
        let first = tag.split(['-', '_']).next().unwrap_or_default();
        match first.to_ascii_lowercase().as_str() {
            "pt" => Some(Self::Pt),
            "en" => Some(Self::En),
            _ => None,
        }
    }

    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Pt => "pt",
            Self::En => "en",
        }
    }

    #[must_use]
    pub fn speaks<S: AsRef<str>>(saved: Option<&str>, had_bridge: bool, preferred: &[S]) -> Self {
        match saved {
            Some("pt") => return Self::Pt,
            Some("en") => return Self::En,
            _ => {}
        }
        if had_bridge && saved != Some(SYSTEM) {
            return Self::Pt;
        }
        let known = preferred.iter().find_map(|tag| Self::of(tag.as_ref()));
        known.unwrap_or(Self::En)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LanguageChoice {
    System,
    Pt,
    En,
}

impl LanguageChoice {
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            SYSTEM => Some(Self::System),
            "pt" => Some(Self::Pt),
            "en" => Some(Self::En),
            _ => None,
        }
    }

    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::System => SYSTEM,
            Self::Pt => "pt",
            Self::En => "en",
        }
    }

    #[must_use]
    pub const fn at_first(had_bridge: bool) -> Self {
        if had_bridge { Self::Pt } else { Self::System }
    }

    #[must_use]
    pub fn speaks<S: AsRef<str>>(self, preferred: &[S]) -> Language {
        Language::speaks(Some(self.word()), false, preferred)
    }
}

pub(crate) fn lenient_language<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<LanguageChoice>, D::Error> {
    let word = serde_json::Value::deserialize(deserializer)?;
    Ok(word.as_str().and_then(LanguageChoice::from_word))
}

#[must_use]
pub fn had_bridge(folder: &Path) -> bool {
    std::fs::read_dir(folder).is_ok_and(|mut all| {
        all.any(|one| one.is_ok_and(|it| it.path().extension().is_some_and(|kind| kind == "json")))
    })
}

#[must_use]
pub fn first_script() -> String {
    format!("window.bridgeLanguage = \"{}\";", now().code())
}

#[must_use]
pub fn now() -> Language {
    if SPEAKS_ENGLISH.load(Ordering::Relaxed) {
        Language::En
    } else {
        Language::Pt
    }
}

pub fn speak(language: Language) {
    SPEAKS_ENGLISH.store(language == Language::En, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::{Language, LanguageChoice, had_bridge};

    #[derive(Deserialize)]
    struct Shared {
        cases: Vec<Case>,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Case {
        why: String,
        saved: Option<String>,
        had_bridge: bool,
        preferred: Vec<String>,
        speaks: String,
    }

    #[test]
    fn what_is_kept_at_the_first_opening_says_the_same_at_the_second() {
        for (had, kept, speaks) in [
            (true, LanguageChoice::Pt, Language::Pt),
            (false, LanguageChoice::System, Language::En),
        ] {
            assert_eq!(LanguageChoice::at_first(had), kept);
            let preferred = ["en-US", "pt-BR"];
            assert_eq!(kept.speaks(&preferred), speaks);
            assert_eq!(Language::speaks(None, had, &preferred), speaks);
            assert_eq!(
                Language::speaks(Some(kept.word()), true, &preferred),
                speaks
            );
        }
    }

    #[test]
    fn only_a_file_the_bridge_kept_says_it_was_here() {
        let folder = std::env::temp_dir().join(format!("bridge-language-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        assert!(!had_bridge(&folder));
        std::fs::create_dir_all(folder.join("themes.json.d")).unwrap();
        assert!(!had_bridge(&folder));
        std::fs::write(folder.join("presets.json"), "[]").unwrap();
        assert!(had_bridge(&folder));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_language_is_the_one_chosen_or_the_one_the_system_speaks() {
        let shared = include_str!("../../../Tests/shared/language.json");
        let shared: Shared = serde_json::from_str(shared).unwrap();
        assert!(shared.cases.len() > 10);
        for case in shared.cases {
            let told = Language::speaks(case.saved.as_deref(), case.had_bridge, &case.preferred);
            assert_eq!(told.code(), case.speaks, "{}", case.why);
        }
    }
}
