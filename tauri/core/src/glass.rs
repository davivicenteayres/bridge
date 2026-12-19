use std::io;

use serde::{Deserialize, Deserializer, Serialize};

pub const MICA_BUILD: u32 = 22_000;
pub const ACRYLIC_BUILD: u32 = 17_134;

pub const BUILD_KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
pub const BUILD_VALUE: &str = "CurrentBuildNumber";
pub const TRANSPARENCY_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
pub const TRANSPARENCY_VALUE: &str = "EnableTransparency";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Glass {
    Mica,
    Acrylic,
    Nenhum,
}

impl Glass {
    pub const ALL: [Self; 3] = [Self::Mica, Self::Acrylic, Self::Nenhum];
    /// What the window uses when the person never chose (no settings file, or an unknown word):
    /// Acrylic, the owner's choice (#11252).
    pub const DEFAULT: Self = Self::Acrylic;

    pub fn wanted(chosen: Option<Self>) -> Self {
        chosen.unwrap_or(Self::DEFAULT)
    }

    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "mica" => Some(Self::Mica),
            "acrylic" => Some(Self::Acrylic),
            "nenhum" => Some(Self::Nenhum),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Mica => "Mica",
            Self::Acrylic => "Acrylic",
            Self::Nenhum => "Nenhum",
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Word {
    Text(String),
    Other(serde::de::IgnoredAny),
}

pub fn lenient_glass<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Glass>, D::Error> {
    Ok(match Word::deserialize(deserializer)? {
        Word::Text(word) => Glass::from_word(&word),
        Word::Other(_) => None,
    })
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowsLooks {
    pub build: Option<u32>,
    pub transparency: Option<bool>,
}

impl WindowsLooks {
    pub fn from_registry(
        build: io::Result<Option<String>>,
        transparency: io::Result<Option<u32>>,
    ) -> Self {
        Self {
            build: build
                .ok()
                .flatten()
                .and_then(|build| build.trim().parse().ok()),
            transparency: match transparency {
                Ok(Some(number)) => Some(number != 0),
                Ok(None) => Some(true),
                Err(_) => None,
            },
        }
    }

    pub fn why_not(self, glass: Glass) -> Option<String> {
        if glass == Glass::Nenhum {
            return None;
        }
        if self.transparency == Some(false) {
            return Some(
                "Os efeitos de transparência estão desligados no Windows (Personalização › Cores)."
                    .to_owned(),
            );
        }
        let needs = match glass {
            Glass::Mica => MICA_BUILD,
            Glass::Acrylic => ACRYLIC_BUILD,
            Glass::Nenhum => 0,
        };
        match self.build {
            None => Some("Não deu pra saber a versão deste Windows.".to_owned()),
            Some(build) if build < needs && glass == Glass::Mica => {
                Some("O Mica só existe no Windows 11.".to_owned())
            }
            Some(build) if build < needs => {
                Some("Este Windows é antigo demais pro Acrylic.".to_owned())
            }
            Some(_) => None,
        }
    }

    pub fn effect(self, chosen: Option<Glass>) -> Option<Glass> {
        Some(Glass::wanted(chosen))
            .filter(|glass| *glass != Glass::Nenhum && self.why_not(*glass).is_none())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlassChoice {
    pub glass: Glass,
    pub label: &'static str,
    pub chosen: bool,
    pub why_not: Option<String>,
}

pub fn choices(looks: WindowsLooks, chosen: Option<Glass>) -> Vec<GlassChoice> {
    let chosen = Glass::wanted(chosen);
    Glass::ALL
        .iter()
        .map(|glass| GlassChoice {
            glass: *glass,
            label: glass.label(),
            chosen: *glass == chosen,
            why_not: looks.why_not(*glass),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlassView {
    pub choices: Vec<GlassChoice>,
    pub in_use: Glass,
    pub next_opening: bool,
}

pub fn glass_view(looks: WindowsLooks, chosen: Option<Glass>, in_use: Option<Glass>) -> GlassView {
    let in_use = in_use.unwrap_or(Glass::Nenhum);
    GlassView {
        choices: choices(looks, chosen),
        in_use,
        next_opening: looks.effect(chosen).unwrap_or(Glass::Nenhum) != in_use,
    }
}

#[cfg(test)]
mod tests;
