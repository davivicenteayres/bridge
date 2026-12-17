#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod settings;

use std::process::ExitCode;

use bridge_core::Computer;
use tauri::Manager;

#[tauri::command]
fn this_computer() -> Computer {
    Computer::current()
}

fn main() -> ExitCode {
    let ran = tauri::Builder::default()
        .setup(|app| {
            let data = app.path().data_dir()?;
            app.manage(settings::SettingsFile::at(data));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            this_computer,
            settings::read_settings,
            settings::set_accepts_warnings,
        ])
        .run(tauri::generate_context!());
    match ran {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("a Bridge não abriu: {error}");
            ExitCode::FAILURE
        }
    }
}
