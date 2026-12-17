#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agents;

use std::process::ExitCode;

use bridge_core::Computer;

#[tauri::command]
fn this_computer() -> Computer {
    Computer::current()
}

fn main() -> ExitCode {
    let ran = tauri::Builder::default()
        .manage(agents::Agents::default())
        .invoke_handler(tauri::generate_handler![
            this_computer,
            agents::list_agents,
            agents::resume_agent,
            agents::end_confirmation,
            agents::end_agent,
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
