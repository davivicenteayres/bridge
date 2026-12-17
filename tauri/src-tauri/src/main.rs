#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agents;
mod presets;
mod settings;

use std::process::ExitCode;

use bridge_core::Computer;
use tauri::Manager;

#[tauri::command]
fn this_computer() -> Computer {
    Computer::current()
}

#[tauri::command]
fn start_section() -> Option<String> {
    bridge_core::demo::section_of(std::env::args())
        .ok()
        .flatten()
}

fn main() -> ExitCode {
    if let Err(why) = bridge_core::demo::section_of(std::env::args()) {
        eprintln!("{why}");
        return ExitCode::FAILURE;
    }
    let demo = bridge_core::demo::wants_demo(std::env::args());
    let demo_ask = bridge_core::demo::wants_demo_ask(std::env::args());
    let agents = if demo {
        agents::Agents::demo()
    } else {
        agents::Agents::default()
    };
    let ran = tauri::Builder::default()
        .setup(move |app| {
            let data = if demo {
                bridge_core::demo::demo_data_dir()
            } else {
                app.path().data_dir()?
            };
            app.manage(if demo {
                settings::SettingsFile::for_demo(data.clone(), demo_ask)
            } else {
                settings::SettingsFile::at(data.clone())
            });
            app.manage(presets::Presets::at(data));
            Ok(())
        })
        .manage(agents)
        .invoke_handler(tauri::generate_handler![
            this_computer,
            start_section,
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
