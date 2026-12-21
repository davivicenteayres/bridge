use std::sync::{Arc, Mutex, PoisonError};

use tauri::State;
use tauri::ipc::Channel;

#[derive(Default)]
pub struct SnapWatch {
    page: Arc<Mutex<Option<Channel<String>>>>,
    #[cfg(windows)]
    overlay: Arc<Mutex<Option<bridge_win_sys::SnapOverlay>>>,
}

#[tauri::command]
pub fn window_snap_watch(watch: State<'_, SnapWatch>, on_event: Channel<String>) {
    *watch.page.lock().unwrap_or_else(PoisonError::into_inner) = Some(on_event);
    #[cfg(windows)]
    refit(&watch.overlay);
}

#[cfg(windows)]
fn refit(overlay: &Mutex<Option<bridge_win_sys::SnapOverlay>>) {
    if let Some(overlay) = *overlay.lock().unwrap_or_else(PoisonError::into_inner) {
        let _ = overlay.fit();
    }
}

#[cfg(windows)]
pub fn attach(window: &tauri::WebviewWindow, watch: &SnapWatch) -> Result<(), String> {
    use bridge_win_sys::{MAXIMIZE_BUTTON, SnapEvent, attach_snap_overlay};
    use tauri::WindowEvent;

    let native = window.hwnd().map_err(|error| error.to_string())?;
    let page = Arc::clone(&watch.page);
    let target = window.clone();
    let overlay = attach_snap_overlay(native.0 as isize, MAXIMIZE_BUTTON, move |event| {
        let word = match event {
            SnapEvent::Enter => "entrar",
            SnapEvent::Leave => "sair",
            SnapEvent::Press => return,
            SnapEvent::Click => {
                let pressed = target.clone();
                let _ = target.run_on_main_thread(move || {
                    let _ = crate::frame::toggle_maximize(&pressed);
                });
                return;
            }
        };
        if let Some(channel) = page.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
            let _ = channel.send(word.to_owned());
        }
    })
    .map_err(|error| error.to_string())?;
    *watch.overlay.lock().unwrap_or_else(PoisonError::into_inner) = Some(overlay);
    let kept = Arc::clone(&watch.overlay);
    window.on_window_event(move |event| {
        if matches!(
            event,
            WindowEvent::Resized(_)
                | WindowEvent::ScaleFactorChanged { .. }
                | WindowEvent::Focused(true)
        ) {
            refit(&kept);
        }
    });
    Ok(())
}
