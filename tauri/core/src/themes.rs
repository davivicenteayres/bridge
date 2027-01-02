use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Deserializer, Serialize};

use crate::text_size::{Motion, TextSize};
use crate::words::settings::settings_look;

pub const BRIDGE_THEME: &str = "bridge";
pub const THEME_ID_MAX: usize = 64;

const BUNDLED: &str = include_str!("../../../Resources/themes.json");
const FIRST_PAINT: &str = include_str!("themes/first-paint.js");
const THEMES_SLOT: &str = "__THEMES__";
const MEASURED: [&str; 9] = [
    "bg", "bg-2", "ink", "ink-2", "ink-3", "accent", "live", "decide", "alert",
];
const DERIVED: [&str; 6] = [
    "on-accent",
    "on-live",
    "on-alert",
    "live-text",
    "decide-text",
    "alert-text",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeSide {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppearanceMode {
    Sistema,
    Escuro,
    Claro,
}

impl AppearanceMode {
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "sistema" => Some(Self::Sistema),
            "escuro" => Some(Self::Escuro),
            "claro" => Some(Self::Claro),
            _ => None,
        }
    }

    pub const fn forced_side(self) -> Option<ThemeSide> {
        match self {
            Self::Sistema => None,
            Self::Escuro => Some(ThemeSide::Dark),
            Self::Claro => Some(ThemeSide::Light),
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Word {
    Text(String),
    Other(serde::de::IgnoredAny),
}

pub fn lenient_mode<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<AppearanceMode>, D::Error> {
    Ok(match Word::deserialize(deserializer)? {
        Word::Text(word) => AppearanceMode::from_word(&word),
        Word::Other(_) => None,
    })
}

pub fn lenient_theme_id<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    Ok(match Word::deserialize(deserializer)? {
        Word::Text(id) if is_theme_id(&id) => Some(id),
        Word::Text(_) | Word::Other(_) => None,
    })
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

    pub fn on_side(&self, id: Option<&str>, side: ThemeSide) -> Option<&ColorTheme> {
        id.and_then(|id| self.theme(id))
            .filter(|theme| theme.appearance == side)
    }

    pub fn ids(&self) -> Vec<&str> {
        self.themes.iter().map(|theme| theme.id.as_str()).collect()
    }

    fn checked(self) -> Result<Self, String> {
        let tokens: BTreeSet<&str> = self.tokens.iter().map(String::as_str).collect();
        if tokens.len() != self.tokens.len() {
            return Err("um token se repete".to_owned());
        }
        if let Some(token) = self.tokens.iter().find(|token| !is_token_name(token)) {
            return Err(format!("o token {token} sai da forma"));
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
        return Some("o derived não tem as seis cores".to_owned());
    }
    if theme.derived.values().any(|color| !is_hex(color)) {
        return Some("uma cor do derived não é #rrggbb".to_owned());
    }
    None
}

fn is_token_name(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= 32
        && token
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PaintedTheme {
    pub id: String,
    pub colors: BTreeMap<String, String>,
}

impl PaintedTheme {
    pub fn of(theme: &ColorTheme) -> Self {
        let colors = theme
            .colors
            .iter()
            .chain(&theme.derived)
            .map(|(token, color)| (format!("--theme-{token}"), color.clone()))
            .collect();
        Self {
            id: theme.id.clone(),
            colors,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PaintedSides {
    pub dark: Option<PaintedTheme>,
    pub light: Option<PaintedTheme>,
    #[serde(rename = "scale", serialize_with = "scale_of")]
    pub text: TextSize,
    pub motion: Motion,
}

fn scale_of<S: serde::Serializer>(text: &TextSize, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_f64(text.scale())
}

impl PaintedSides {
    pub fn chosen(book: &ThemeBook, dark: Option<&str>, light: Option<&str>) -> Self {
        Self {
            dark: book.on_side(dark, ThemeSide::Dark).map(PaintedTheme::of),
            light: book.on_side(light, ThemeSide::Light).map(PaintedTheme::of),
            text: TextSize::default(),
            motion: Motion::default(),
        }
    }

    pub fn with_text(self, text: Option<TextSize>, motion: Option<Motion>) -> Self {
        Self {
            text: text.unwrap_or_default(),
            motion: motion.unwrap_or_default(),
            ..self
        }
    }

    pub fn first_paint_script(&self) -> Result<String, String> {
        let themes = serde_json::to_string(self).map_err(|why| why.to_string())?;
        Ok(FIRST_PAINT.replace(THEMES_SLOT, &themes))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppearanceView {
    pub mode: AppearanceMode,
    pub dark: Option<String>,
    pub light: Option<String>,
    pub size: TextSize,
    pub motion: Motion,
}

impl AppearanceView {
    pub fn of(book: &ThemeBook, settings: &crate::Settings) -> Self {
        Self {
            mode: settings.appearance_mode.unwrap_or(AppearanceMode::Sistema),
            dark: book
                .on_side(settings.dark_theme.as_deref(), ThemeSide::Dark)
                .map(|theme| theme.id.clone()),
            light: book
                .on_side(settings.light_theme.as_deref(), ThemeSide::Light)
                .map(|theme| theme.id.clone()),
            size: settings.text_size.unwrap_or_default(),
            motion: settings.motion.unwrap_or_default(),
        }
    }
}

pub fn theme_choice(book: &ThemeBook, side: ThemeSide, id: &str) -> Result<Option<String>, String> {
    if id == BRIDGE_THEME {
        return Ok(None);
    }
    book.on_side(Some(id), side)
        .map(|theme| Some(theme.id.clone()))
        .ok_or_else(|| settings_look::theme_not_here().to_owned())
}

pub const FIRST_PAINT_LINE: &str = "Tema na primeira pintura";

pub fn first_paint_line(book: &ThemeBook, id: Option<&str>) -> String {
    match id {
        None => format!("{FIRST_PAINT_LINE}: nenhum (o visual da Bridge)."),
        Some(id) => match book.theme(id) {
            Some(theme) => format!("{FIRST_PAINT_LINE}: {}.", theme.id),
            None => format!("{FIRST_PAINT_LINE}: um tema que esta Bridge não conhece."),
        },
    }
}

pub const FIRST_TEXT_LINE: &str = "Texto na primeira pintura";

pub fn first_text_line(scale: f64, motion: Option<&str>) -> String {
    let size = TextSize::ALL
        .into_iter()
        .find(|size| (size.scale() - scale).abs() < 1e-6)
        .map_or("um tamanho que esta Bridge não conhece", TextSize::word);
    let motion = match motion.map(Motion::from_word) {
        None => "o movimento do sistema",
        Some(Some(Motion::Reduzido)) => "movimento reduzido",
        Some(Some(Motion::Completo)) => "movimento completo",
        Some(None) => "um movimento que esta Bridge não conhece",
    };
    format!("{FIRST_TEXT_LINE}: {size}, {motion}.")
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
