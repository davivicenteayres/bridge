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
    let agents = if demo {
        agents::Agents::demo()
    } else {
        agents::Agents::default()
    };
    let built = tauri::Builder::default()
        .setup(move |app| {
            let data = if demo {
                bridge_core::demo::demo_data_dir()
            } else {
                app.path().data_dir()?
            };
            app.manage(presets::Presets::at(data));
            if demo
                && let Some(window) = app.get_webview_window("main")
                && let Err(why) = window.set_focus()
            {
                eprintln!("não trouxe a janela da demonstração pra frente: {why}");
            }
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
        ])
        .build(tauri::generate_context!());
    let app = match built {
        Ok(app) => app,
        Err(error) => {
            eprintln!("a Bridge não abriu: {error}");
            return ExitCode::FAILURE;
        }
    };
    app.run(move |_, event| {
        if demo && matches!(event, tauri::RunEvent::Exit) {
            let folder = bridge_core::demo::demo_data_dir();
            if let Err(why) = bridge_core::demo::forget_demo_data(&folder) {
                eprintln!("não apaguei {}: {why}", folder.display());
            }
        }
    });
    ExitCode::SUCCESS
}
