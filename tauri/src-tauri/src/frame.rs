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
    fn drag(&self) -> Result<(), String> {
        self.0.start_dragging().map_err(|error| error.to_string())
    }
    fn system_menu(&self) -> Result<(), String> {
        open_menu_later(&self.0);
        Ok(())
    }
}

#[cfg(windows)]
fn open_menu_later(window: &WebviewWindow) {
    let window = window.clone();
    drop(tauri::async_runtime::spawn(async move {
        let target = window.clone();
        let asked = window.run_on_main_thread(move || {
            let opened = target
                .hwnd()
                .map_err(|error| error.to_string())
                .and_then(|native| {
                    bridge_win_sys::open_system_menu(native.0 as isize)
                        .map_err(|error| error.to_string())
                });
            if let Err(why) = opened {
                say_no_menu(&why);
            }
        });
        if let Err(why) = asked {
            say_no_menu(&why.to_string());
        }
    }));
}

#[cfg(windows)]
fn say_no_menu(why: &str) {
    bridge_core::log::write(
        bridge_core::log::Level::Error,
        bridge_core::log::Area::App,
        &bridge_core::frame::menu_missing_line(why),
    );
}

#[cfg(not(windows))]
fn open_menu_later(_window: &WebviewWindow) {}

#[tauri::command]
pub fn window_action(window: WebviewWindow, word: String) -> Result<bool, String> {
    let Some(action) = WindowAction::from_word(&word) else {
        return Err(format!(
            "\"{word}\" não é um pedido da barra: só minimizar, maximizar, fechar, arrastar ou menu."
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
