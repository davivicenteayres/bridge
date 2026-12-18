use bridge_core::Computer;
use bridge_core::glass::{Glass, GlassView, WindowsLooks, glass_view};
use tauri::State;

use crate::settings::SettingsFile;

pub struct GlassNow {
    computer: Computer,
    in_use: Option<Glass>,
}

#[cfg(windows)]
fn read_looks() -> WindowsLooks {
    use bridge_core::glass::{BUILD_KEY, BUILD_VALUE, TRANSPARENCY_KEY, TRANSPARENCY_VALUE};
    use bridge_win_sys::{Hive, read_dword, read_text};
    WindowsLooks::from_registry(
        read_text(Hive::LocalMachine, BUILD_KEY, BUILD_VALUE),
        read_dword(Hive::CurrentUser, TRANSPARENCY_KEY, TRANSPARENCY_VALUE),
    )
}

#[cfg(not(windows))]
fn read_looks() -> WindowsLooks {
    WindowsLooks::default()
}

impl GlassNow {
    pub fn at_opening(computer: Computer, chosen: Option<Glass>) -> Self {
        let wants = chosen.filter(|glass| *glass != Glass::Nenhum && computer == Computer::Windows);
        let in_use = wants.and_then(|_| read_looks().effect(chosen));
        Self { computer, in_use }
    }

    pub const fn in_use(&self) -> Option<Glass> {
        self.in_use
    }

    fn looks(&self) -> WindowsLooks {
        if self.computer == Computer::Windows {
            read_looks()
        } else {
            WindowsLooks::default()
        }
    }
}

#[tauri::command]
pub fn glass_in_use(now: State<'_, GlassNow>) -> Glass {
    now.in_use.unwrap_or(Glass::Nenhum)
}

#[tauri::command]
pub fn glass_choices(now: State<'_, GlassNow>, settings: State<'_, SettingsFile>) -> GlassView {
    glass_view(now.looks(), settings.window_glass(), now.in_use)
}

#[tauri::command]
pub fn choose_glass(
    now: State<'_, GlassNow>,
    settings: State<'_, SettingsFile>,
    word: String,
) -> Result<GlassView, String> {
    let Some(glass) = Glass::from_word(&word) else {
        return Err(format!(
            "\"{word}\" não é um vidro da janela: só Mica, Acrylic ou Nenhum."
        ));
    };
    let saved = settings.set_window_glass(glass)?;
    Ok(glass_view(now.looks(), saved.window_glass, now.in_use))
}
