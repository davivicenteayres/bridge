use std::sync::{Arc, Mutex, PoisonError};

use bridge_core::glass::{Glass, GlassView, WindowsLooks, glass_view, windows_looks};
use bridge_core::log::{BridgeLog, LoggingRunner};
use bridge_core::{CommandRunner, Computer, ProcessRunner};
use tauri::State;

use crate::settings::SettingsFile;

pub struct GlassNow {
    in_use: Option<Glass>,
    looks: Mutex<Option<WindowsLooks>>,
    runner: Arc<dyn CommandRunner>,
}

fn system_root() -> Option<String> {
    std::env::var("SystemRoot").ok()
}

impl GlassNow {
    pub fn at_opening(computer: Computer, chosen: Option<Glass>, log: Arc<BridgeLog>) -> Self {
        let runner: Arc<dyn CommandRunner> = Arc::new(LoggingRunner::new(ProcessRunner, log));
        let wants = chosen.filter(|glass| *glass != Glass::Nenhum && computer == Computer::Windows);
        let looks = wants.map(|_| {
            tauri::async_runtime::block_on(windows_looks(runner.as_ref(), system_root().as_deref()))
        });
        let in_use = looks.and_then(|looks| looks.effect(chosen));
        Self {
            in_use,
            looks: Mutex::new(looks.filter(|looks| looks.build.is_some())),
            runner,
        }
    }

    pub const fn in_use(&self) -> Option<Glass> {
        self.in_use
    }

    async fn looks(&self) -> WindowsLooks {
        let known = *self.looks.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(looks) = known {
            return looks;
        }
        let looks = windows_looks(self.runner.as_ref(), system_root().as_deref()).await;
        if looks.build.is_some() {
            *self.looks.lock().unwrap_or_else(PoisonError::into_inner) = Some(looks);
        }
        looks
    }

    async fn view(&self, chosen: Option<Glass>) -> GlassView {
        glass_view(self.looks().await, chosen, self.in_use)
    }
}

#[tauri::command]
pub fn glass_in_use(now: State<'_, GlassNow>) -> Glass {
    now.in_use.unwrap_or(Glass::Nenhum)
}

#[tauri::command]
pub async fn glass_choices(
    now: State<'_, GlassNow>,
    settings: State<'_, SettingsFile>,
) -> Result<GlassView, String> {
    Ok(now.view(settings.window_glass()).await)
}

#[tauri::command]
pub async fn choose_glass(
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
    Ok(now.view(saved.window_glass).await)
}
