#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agents;
mod presets;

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
            app.manage(presets::Presets::at(data));
            Ok(())
        })
        .manage(agents::Agents::default())
        .invoke_handler(tauri::generate_handler![
            this_computer,
            agents::list_agents,
            agents::resume_agent,
            agents::end_confirmation,
            agents::end_agent,
            presets::preset_choices,
            presets::list_presets,
            presets::save_preset,
            presets::create_preset,
            presets::duplicate_preset,
            presets::reset_preset,
            presets::delete_preset,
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
