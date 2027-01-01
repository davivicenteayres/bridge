use std::sync::atomic::{AtomicBool, Ordering};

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

    use super::Language;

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
