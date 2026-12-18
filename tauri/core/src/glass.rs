use std::time::Duration;

use serde::{Deserialize, Deserializer, Serialize};

use crate::command::{CommandRequest, CommandRunner};
use crate::log::Area;

pub const MICA_BUILD: u32 = 22_000;
pub const ACRYLIC_BUILD: u32 = 17_134;

const BUILD_KEY: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion";
const BUILD_VALUE: &str = "CurrentBuildNumber";
const TRANSPARENCY_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const TRANSPARENCY_VALUE: &str = "EnableTransparency";
const TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Glass {
    Mica,
    Acrylic,
    Nenhum,
}

impl Glass {
    pub const ALL: [Self; 3] = [Self::Mica, Self::Acrylic, Self::Nenhum];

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
        chosen.filter(|glass| *glass != Glass::Nenhum && self.why_not(*glass).is_none())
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
    let chosen = chosen.unwrap_or(Glass::Nenhum);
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

fn reg_query(system_root: Option<&str>, key: &str, value: &str) -> CommandRequest {
    let root = system_root
        .map(|root| root.trim_end_matches('\\'))
        .filter(|root| !root.is_empty())
        .unwrap_or(r"C:\Windows");
    CommandRequest::new(
        format!(r"{root}\System32\reg.exe"),
        ["query", key, "/v", value],
        TIMEOUT,
    )
    .dying_with_the_bridge()
    .expecting([1])
    .in_area(Area::App)
}

pub fn build_request(system_root: Option<&str>) -> CommandRequest {
    reg_query(system_root, BUILD_KEY, BUILD_VALUE)
}

pub fn transparency_request(system_root: Option<&str>) -> CommandRequest {
    reg_query(system_root, TRANSPARENCY_KEY, TRANSPARENCY_VALUE)
}

fn value_of<'a>(stdout: &'a str, value: &str) -> Option<&'a str> {
    stdout.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        (words.next() == Some(value))
            .then(|| words.nth(1))
            .flatten()
    })
}

pub fn parse_build(stdout: &str) -> Option<u32> {
    value_of(stdout, BUILD_VALUE)?.parse().ok()
}

pub fn parse_transparency(stdout: &str) -> Option<bool> {
    let word = value_of(stdout, TRANSPARENCY_VALUE)?;
    let number = word.strip_prefix("0x").map_or_else(
        || word.parse().ok(),
        |hex| u32::from_str_radix(hex, 16).ok(),
    )?;
    Some(number != 0)
}

pub async fn windows_looks(runner: &dyn CommandRunner, system_root: Option<&str>) -> WindowsLooks {
    let build = runner.run(build_request(system_root)).await;
    let transparency = runner.run(transparency_request(system_root)).await;
    WindowsLooks {
        build: build
            .succeeded()
            .then(|| parse_build(&build.stdout))
            .flatten(),
        transparency: if transparency.succeeded() {
            parse_transparency(&transparency.stdout)
        } else if transparency.exit_code == 1 {
            Some(true)
        } else {
            None
        },
    }
}

#[cfg(test)]
mod tests;
