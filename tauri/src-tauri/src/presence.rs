#[cfg(windows)]
#[tauri::command]
pub async fn presence_is_missing() -> bool {
    tauri::async_runtime::spawn_blocking(bridge_win_sys::presence_is_missing)
        .await
        .unwrap_or(false)
}

#[cfg(windows)]
#[tauri::command]
pub async fn confirm_presence(
    window: tauri::WebviewWindow,
    reason: String,
) -> Result<&'static str, String> {
    use bridge_win_sys::Presence;

    let native = window.hwnd().map_err(|error| error.to_string())?.0 as isize;
    let said = tauri::async_runtime::spawn_blocking(move || {
        bridge_win_sys::confirm_presence(native, &reason)
    })
    .await;
    Ok(match said {
        Ok(Presence::Confirmed) => "confirmed",
        Ok(Presence::Canceled) => "canceled",
        Ok(Presence::Missing) => "missing",
        Ok(Presence::Failed) | Err(_) => "failed",
    })
}

#[cfg(not(windows))]
#[tauri::command]
pub fn presence_is_missing() -> bool {
    false
}

#[cfg(not(windows))]
#[tauri::command]
pub fn confirm_presence() -> &'static str {
    "failed"
}
