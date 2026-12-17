#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agents;
mod elo;
mod game_mode;
mod mac_moves;
mod mac_view;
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
    let demo_approval = bridge_core::demo::wants_demo_approval(std::env::args());
    let demo_runner = demo.then(|| bridge_core::demo::demo_runner(Computer::current()));
    let agents = match &demo_runner {
        Some(runner) => agents::Agents::demo(runner.clone()),
        None => agents::Agents::default(),
    };
    let elo = if demo {
        elo::Elo::demo()
    } else {
        elo::Elo::real()
    };
    let link = elo.clone();
    let built = tauri::Builder::default()
        .setup(move |app| {
            elo::start(app.handle(), &link, demo, demo_approval);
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
            app.manage(match &demo_runner {
                Some(runner) => game_mode::WindowsGameMode::demo(runner.clone(), &data),
                None => game_mode::WindowsGameMode::at(&data),
            });
            app.manage(presets::Presets::at(data));
            let mac = mac_view::link(demo);
            let watching = mac.clone();
            tauri::async_runtime::spawn(async move { watching.watch_forever().await });
            app.manage(mac);
            if demo
                && let Some(window) = app.get_webview_window("main")
                && let Err(why) = window.set_focus()
            {
                eprintln!("não trouxe a janela da demonstração pra frente: {why}");
            }
            Ok(())
        })
        .manage(agents)
        .manage(elo)
        .manage(mac_moves::Moves::default())
        .invoke_handler(tauri::generate_handler![
            this_computer,
            start_section,
            agents::list_agents,
            agents::resume_agent,
            game_mode::windows_mode,
            mac_view::mac_view,
            game_mode::switch_windows_mode,
            game_mode::cancel_windows_mode,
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
            elo::elo_state,
            elo::elo_key_state,
            elo::elo_register,
            elo::elo_approvals,
            elo::elo_answer,
            mac_moves::mac_moves_offered,
            mac_moves::mac_move,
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
