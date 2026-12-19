use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

pub const BRIDGE_THEME: &str = "bridge";
pub const THEME_ID_MAX: usize = 64;

const BUNDLED: &str = include_str!("../../../Resources/themes.json");
const MEASURED: [&str; 9] = [
    "bg", "bg-2", "ink", "ink-2", "ink-3", "accent", "live", "decide", "alert",
];
const DERIVED: [&str; 4] = ["on-accent", "live-text", "decide-text", "alert-text"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeSide {
    Dark,
    Light,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColorTheme {
    pub id: String,
    pub name: String,
    pub appearance: ThemeSide,
    pub colors: BTreeMap<String, String>,
    pub derived: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeftOut {
    pub id: String,
    pub name: String,
    pub why: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeBook {
    pub tokens: Vec<String>,
    pub themes: Vec<ColorTheme>,
    #[serde(default)]
    pub left: Vec<LeftOut>,
}

impl ThemeBook {
    pub fn bundled() -> Self {
        Self::read(BUNDLED).unwrap_or_default()
    }

    pub fn read(text: &str) -> Result<Self, String> {
        let book: Self = serde_json::from_str(text).map_err(|why| why.to_string())?;
        book.checked()
    }

    pub fn theme(&self, id: &str) -> Option<&ColorTheme> {
        if !is_theme_id(id) {
            return None;
        }
        self.themes.iter().find(|theme| theme.id == id)
    }

    pub fn ids(&self) -> Vec<&str> {
        self.themes.iter().map(|theme| theme.id.as_str()).collect()
    }

    fn checked(self) -> Result<Self, String> {
        let tokens: BTreeSet<&str> = self.tokens.iter().map(String::as_str).collect();
        if tokens.len() != self.tokens.len() {
            return Err("um token se repete".to_owned());
        }
        if let Some(token) = MEASURED.iter().find(|token| !tokens.contains(*token)) {
            return Err(format!("falta o token {token}"));
        }
        let mut seen = BTreeSet::new();
        for theme in &self.themes {
            theme_problem(theme, &tokens)
                .map_or(Ok(()), |why| Err(format!("tema {}: {why}", theme.id)))?;
            if !seen.insert(theme.id.as_str()) {
                return Err(format!("o tema {} se repete", theme.id));
            }
        }
        Ok(self)
    }
}

fn theme_problem(theme: &ColorTheme, tokens: &BTreeSet<&str>) -> Option<String> {
    if !is_theme_id(&theme.id) || theme.id == BRIDGE_THEME {
        return Some("id fora da forma".to_owned());
    }
    if theme.name.trim().is_empty() {
        return Some("sem nome".to_owned());
    }
    let colors: BTreeSet<&str> = theme.colors.keys().map(String::as_str).collect();
    if &colors != tokens {
        return Some("as cores não são os tokens do arquivo".to_owned());
    }
    if let Some((token, _)) = theme.colors.iter().find(|(_, color)| !is_color(color)) {
        return Some(format!("{token} não é uma cor"));
    }
    if let Some(token) = MEASURED
        .iter()
        .find(|token| !theme.colors.get(**token).is_some_and(|color| is_hex(color)))
    {
        return Some(format!("{token} tem de ser #rrggbb"));
    }
    let derived: BTreeSet<&str> = theme.derived.keys().map(String::as_str).collect();
    if derived != DERIVED.into_iter().collect() {
        return Some("o derived não tem as quatro cores".to_owned());
    }
    if theme.derived.values().any(|color| !is_hex(color)) {
        return Some("uma cor do derived não é #rrggbb".to_owned());
    }
    None
}

pub fn is_theme_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= THEME_ID_MAX
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_hex(color: &str) -> bool {
    color.strip_prefix('#').is_some_and(|digits| {
        digits.len() == 6
            && digits
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

fn is_byte(part: &str) -> bool {
    (1..=3).contains(&part.len())
        && part.bytes().all(|b| b.is_ascii_digit())
        && part.parse::<u16>().is_ok_and(|value| value <= 255)
}

fn is_alpha(part: &str) -> bool {
    if part == "0" || part == "1" {
        return true;
    }
    let fraction = part.strip_prefix("0.").or_else(|| part.strip_prefix('.'));
    fraction.is_some_and(|digits| {
        (1..=4).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit())
    })
}

pub fn is_color(color: &str) -> bool {
    if is_hex(color) {
        return true;
    }
    let Some(inside) = color
        .strip_prefix("rgb(")
        .and_then(|rest| rest.strip_suffix(')'))
    else {
        return false;
    };
    let Some((channels, alpha)) = inside.split_once(" / ") else {
        return false;
    };
    let parts: Vec<&str> = channels.split(' ').collect();
    parts.len() == 3 && parts.iter().all(|part| is_byte(part)) && is_alpha(alpha)
}

#[cfg(test)]
mod tests;
