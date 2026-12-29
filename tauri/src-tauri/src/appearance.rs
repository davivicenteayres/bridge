use bridge_core::text_size::{Motion, TextSize};
use bridge_core::themes::{AppearanceMode, AppearanceView, ThemeBook, ThemeSide, theme_choice};
use tauri::{AppHandle, Manager, State};

use crate::settings::SettingsFile;
use crate::window::MAIN;

pub struct Themes(pub ThemeBook);

fn side_of(word: &str) -> Result<ThemeSide, String> {
    match word {
        "dark" => Ok(ThemeSide::Dark),
        "light" => Ok(ThemeSide::Light),
        _ => Err(format!("\"{word}\" não é um lado: só dark ou light.")),
    }
}

fn window_theme(mode: AppearanceMode) -> Option<tauri::Theme> {
    mode.forced_side().map(|side| match side {
        ThemeSide::Dark => tauri::Theme::Dark,
        ThemeSide::Light => tauri::Theme::Light,
    })
}

#[tauri::command]
pub fn appearance(
    themes: State<'_, Themes>,
    settings: State<'_, SettingsFile>,
) -> Result<AppearanceView, String> {
    Ok(AppearanceView::of(&themes.0, &settings.load()?))
}

#[tauri::command]
pub fn choose_mode(
    app: AppHandle,
    themes: State<'_, Themes>,
    settings: State<'_, SettingsFile>,
    word: String,
) -> Result<AppearanceView, String> {
    let Some(mode) = AppearanceMode::from_word(&word) else {
        return Err(format!(
            "\"{word}\" não é um modo: só Sistema, Escuro ou Claro."
        ));
    };
    let before = settings
        .load()?
        .appearance_mode
        .unwrap_or(AppearanceMode::Sistema);
    let window = app.get_webview_window(MAIN);
    if let Some(window) = &window {
        window
            .set_theme(window_theme(mode))
            .map_err(|why| format!("A janela não trocou de modo: {why}"))?;
    }
    match settings.set_mode(mode) {
        Ok(saved) => Ok(AppearanceView::of(&themes.0, &saved)),
        Err(why) => {
            if let Some(window) = &window
                && let Err(stuck) = window.set_theme(window_theme(before))
            {
                return Err(format!(
                    "{why} E a janela não voltou ao modo de antes: {stuck}"
                ));
            }
            Err(why)
        }
    }
}

#[tauri::command]
pub fn choose_theme(
    themes: State<'_, Themes>,
    settings: State<'_, SettingsFile>,
    side: String,
    id: String,
) -> Result<AppearanceView, String> {
    let side = side_of(&side)?;
    let chosen = theme_choice(&themes.0, side, &id)?;
    let saved = settings.choose_theme(side, chosen)?;
    Ok(AppearanceView::of(&themes.0, &saved))
}

#[tauri::command]
pub fn choose_text_size(
    themes: State<'_, Themes>,
    settings: State<'_, SettingsFile>,
    word: String,
) -> Result<AppearanceView, String> {
    let Some(size) = TextSize::from_word(&word) else {
        return Err(format!(
            "\"{word}\" não é um tamanho: só Pequeno, Padrão, Grande, Maior ou Máximo."
        ));
    };
    let saved = settings.set_text_size(size)?;
    Ok(AppearanceView::of(&themes.0, &saved))
}

#[tauri::command]
pub fn choose_motion(
    themes: State<'_, Themes>,
    settings: State<'_, SettingsFile>,
    word: String,
) -> Result<AppearanceView, String> {
    let Some(motion) = Motion::from_word(&word) else {
        return Err(format!(
            "\"{word}\" não é um movimento: só Completo ou Reduzido."
        ));
    };
    let saved = settings.set_motion(motion)?;
    Ok(AppearanceView::of(&themes.0, &saved))
}
