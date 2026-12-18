use std::sync::{Mutex, PoisonError};

use bridge_core::accent::{AccentTones, AccentView, read_line};
use bridge_core::log::{self, Area, Level};
use tauri::State;

#[derive(Default)]
pub struct AccentSaid(Mutex<Option<String>>);

#[cfg(windows)]
fn read_tones() -> Option<Result<AccentTones, String>> {
    use bridge_core::accent::Rgb;
    let rgb = |[red, green, blue]: [u8; 3]| Rgb { red, green, blue };
    Some(
        bridge_win_sys::accent_tones()
            .map(|read| AccentTones {
                on_light: rgb(read.on_light),
                on_dark: rgb(read.on_dark),
            })
            .map_err(|error| error.message()),
    )
}

#[cfg(not(windows))]
const fn read_tones() -> Option<Result<AccentTones, String>> {
    None
}

#[tauri::command]
pub fn accent_colors(said: State<'_, AccentSaid>) -> Option<AccentView> {
    let read = read_tones()?;
    let line = read_line(&read);
    let mut last = said.0.lock().unwrap_or_else(PoisonError::into_inner);
    if last.as_deref() != Some(line.as_str()) {
        log::write(Level::Info, Area::App, &line);
        *last = Some(line);
    }
    read.ok().map(AccentView::from)
}
