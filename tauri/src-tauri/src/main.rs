#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agents;
mod game_mode;

use std::process::ExitCode;

use bridge_core::Computer;
use tauri::Manager;

#[tauri::command]
fn this_computer() -> Computer {
    Computer::current()
}

fn main() -> ExitCode {
    let ran = tauri::Builder::default()
        .manage(agents::Agents::default())
        .setup(|app| {
            let data = app.path().data_dir()?;
            app.manage(game_mode::WindowsGameMode::at(&data));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            this_computer,
            agents::list_agents,
            agents::resume_agent,
            game_mode::windows_mode,
            game_mode::switch_windows_mode,
            game_mode::cancel_windows_mode,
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
