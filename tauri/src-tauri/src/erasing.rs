use std::path::Path;

use bridge_core::ProcessRunner;
use bridge_core::erasing::{Told, erase};
use bridge_core::words::erasing::erase_told;
use tauri::{AppHandle, Manager, State};

use crate::host::Host;
use crate::settings::OpensWithWindows;

pub struct MayErase(pub bool);

#[cfg(windows)]
fn shows(lines: &[String]) {
    bridge_win_sys::show_message("Bridge", &lines.join("\n\n"));
}

#[cfg(not(windows))]
fn shows(lines: &[String]) {
    eprintln!("{}", lines.join("\n"));
}

#[tauri::command]
pub async fn erase_here(
    app: AppHandle,
    may: State<'_, MayErase>,
    host: State<'_, Host>,
    opens: State<'_, OpensWithWindows>,
) -> Result<(), Vec<String>> {
    let program = std::env::current_exe().ok();
    let folder = program.as_deref().and_then(Path::parent);
    let Some(folder) = folder.filter(|_| may.0) else {
        return Err(vec![erase_told::not_opened().to_owned()]);
    };
    let keeper = host.keeper();
    let closing = keeper.clone();
    let closed = tauri::async_runtime::spawn_blocking(move || {
        if let Some(keeper) = closing {
            keeper.stop();
        }
    });
    drop(closed.await);
    let log = bridge_core::log::active();
    if let Some(log) = &log {
        log.release();
    }
    let mut lines = match erase(&ProcessRunner, folder).await {
        Told::Erased(lines) => lines,
        Told::Stayed(lines) => {
            if let Some(log) = log {
                log.reopen();
            }
            if let Some(keeper) = keeper {
                keeper.resume();
            }
            return Err(lines);
        }
    };
    if let Err(why) = opens.turn_off().await {
        lines.push(why);
    }
    lines.push(erase_told::closes().to_owned());
    for window in app.webview_windows().values() {
        drop(window.clear_all_browsing_data());
    }
    drop(tauri::async_runtime::spawn_blocking(move || shows(&lines)).await);
    drop(erase(&ProcessRunner, folder).await);
    std::process::exit(0);
}
