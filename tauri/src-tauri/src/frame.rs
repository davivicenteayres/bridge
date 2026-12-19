use bridge_core::frame::{WindowAction, WindowControl, act};
use tauri::WebviewWindow;

struct Live(WebviewWindow);

impl WindowControl for Live {
    fn minimize(&self) -> Result<(), String> {
        self.0.minimize().map_err(|error| error.to_string())
    }
    fn maximize(&self) -> Result<(), String> {
        self.0.maximize().map_err(|error| error.to_string())
    }
    fn unmaximize(&self) -> Result<(), String> {
        self.0.unmaximize().map_err(|error| error.to_string())
    }
    fn close(&self) -> Result<(), String> {
        self.0.close().map_err(|error| error.to_string())
    }
    fn is_maximized(&self) -> Result<bool, String> {
        self.0.is_maximized().map_err(|error| error.to_string())
    }
}

#[tauri::command]
pub fn window_action(window: WebviewWindow, word: String) -> Result<bool, String> {
    let Some(action) = WindowAction::from_word(&word) else {
        return Err(format!(
            "\"{word}\" não é um botão da janela: só minimizar, maximizar ou fechar."
        ));
    };
    act(&Live(window), action)
}

#[cfg(windows)]
pub fn toggle_maximize(window: &WebviewWindow) -> Result<bool, String> {
    act(&Live(window.clone()), WindowAction::Maximize)
}

#[tauri::command]
pub fn window_maximized(window: WebviewWindow) -> Result<bool, String> {
    Live(window).is_maximized()
}
