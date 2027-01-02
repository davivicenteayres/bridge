#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod accent;
mod agents;
mod appearance;
mod closing;
mod elo;
mod erasing;
mod frame;
mod game_mode;
mod glass;
mod history;
mod home_road;
mod host;
mod log_place;
mod mac_moves;
mod mac_view;
mod notice;
mod presence;
mod presets;
mod settings;
mod sheets;
mod snap;
mod trace;
mod tray;
mod window;

use std::process::ExitCode;
use std::sync::Arc;
use std::time::SystemTime;

use bridge_core::Computer;
use bridge_core::instance::Opening;
use bridge_core::log::{AppLog, Area, Level, LogFile, exit_reason, page_load_line};
use tauri::Manager;
use tauri::webview::PageLoadEvent;

use crate::closing::Closing;

#[tauri::command]
fn this_computer() -> Computer {
    Computer::current()
}

#[tauri::command]
fn demo_start() -> bool {
    bridge_core::demo::wants_demo_start(std::env::args())
}

#[tauri::command]
fn start_section() -> Option<String> {
    bridge_core::demo::section_of(std::env::args())
        .ok()
        .flatten()
}

#[tauri::command]
fn demo_free() -> bool {
    bridge_core::demo::wants_demo_free(std::env::args())
}

#[tauri::command]
fn start_sheet() -> bool {
    bridge_core::demo::wants_demo_sheet(std::env::args())
}

#[tauri::command]
fn start_menu() -> bool {
    bridge_core::demo::wants_demo_menu(std::env::args())
}

#[tauri::command]
fn first_open() -> Option<bridge_core::demo::FirstOpen> {
    bridge_core::demo::demo_first_open(std::env::args())
}

#[tauri::command]
fn first_open_passage(passage: bridge_core::trace::FirstOpenPassage) -> Result<(), String> {
    if !first_open().is_some_and(|asked| asked.measured) {
        return Err("a medida só roda com --demo-first-open-measure.".to_owned());
    }
    let line = bridge_core::trace::passage_line(&passage)?;
    bridge_core::log::write(
        bridge_core::log::Level::Info,
        bridge_core::log::Area::App,
        &line,
    );
    Ok(())
}

#[tauri::command]
fn demo_scroll_to() -> Option<String> {
    bridge_core::demo::demo_scroll_to(std::env::args())
}

#[tauri::command]
fn demo_computer() -> Option<String> {
    bridge_core::demo::demo_computer(std::env::args())
}

fn home() -> Option<String> {
    std::env::var(match Computer::current() {
        Computer::Windows => "USERPROFILE",
        Computer::Mac => "HOME",
    })
    .ok()
}

fn open_log(demo: bool) -> Arc<AppLog> {
    let computer = Computer::current();
    let variable = |name: &str| std::env::var(name).ok();
    let place = match computer {
        Computer::Windows => "Windows",
        Computer::Mac => "Mac",
    };
    let file = if demo {
        Some(LogFile::new(
            bridge_core::demo::demo_data_dir().join("Logs"),
            "bridge",
        ))
    } else {
        LogFile::standard(
            computer,
            variable("LOCALAPPDATA").as_deref(),
            variable("HOME").as_deref(),
        )
    };
    let mode = if demo { " (demonstração)" } else { "" };
    let what = format!("Bridge {} no {place}{mode}", bridge_core::VERSION);
    Arc::new(AppLog::open(
        file,
        home().as_deref().unwrap_or_default(),
        std::process::id(),
        &what,
        SystemTime::now(),
    ))
}

fn log_panics(log: &Arc<AppLog>) {
    let log = Arc::clone(log);
    let print = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log.panicked(&info.to_string());
        print(info);
    }));
}

#[cfg(unix)]
fn close_on_signals(app: tauri::AppHandle, closing: Arc<Closing>) {
    use tokio::signal::unix::{SignalKind, signal};

    drop(tauri::async_runtime::spawn(async move {
        let (Ok(mut terminate), Ok(mut interrupt), Ok(mut hangup)) = (
            signal(SignalKind::terminate()),
            signal(SignalKind::interrupt()),
            signal(SignalKind::hangup()),
        ) else {
            return;
        };
        let name = tokio::select! {
            _ = terminate.recv() => "SIGTERM",
            _ = interrupt.recv() => "SIGINT",
            _ = hangup.recv() => "SIGHUP",
        };
        closing.begin(&format!("sinal {name}"), Level::Info);
        app.exit(0);
    }));
}

#[cfg(not(unix))]
fn close_on_signals(_app: tauri::AppHandle, _closing: Arc<Closing>) {}

fn main() -> ExitCode {
    #[cfg(windows)]
    if let Some(process_id) = bridge_core::terminal_window::asked_console(std::env::args()) {
        bridge_core::terminal_window::tell_console(process_id);
    }
    if let Err(why) = bridge_core::demo::section_of(std::env::args()) {
        eprintln!("{why}");
        return ExitCode::FAILURE;
    }
    let demo_count = match bridge_core::demo::demo_session_count(std::env::args()) {
        Ok(count) => count,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::FAILURE;
        }
    };
    let demo = bridge_core::demo::wants_demo(std::env::args());
    let demo_ask = bridge_core::demo::wants_demo_ask(std::env::args());
    let demo_approval = bridge_core::demo::wants_demo_approval(std::env::args())
        || bridge_core::demo::wants_demo_approval_message(std::env::args())
        || bridge_core::demo::wants_demo_approval_agent(std::env::args());
    let demo_tray_ask = bridge_core::demo::wants_demo_tray_ask(std::env::args());
    settings::speaks_before_the_window(demo);
    let alone = match bridge_core::instance::open(demo, std::env::args()) {
        Opening::First(alone) => alone,
        Opening::Second(None) => return ExitCode::SUCCESS,
        Opening::Second(Some(why)) => {
            eprintln!("{why}");
            return ExitCode::FAILURE;
        }
        Opening::Refused(why) => {
            eprintln!("{why}");
            #[cfg(windows)]
            if !bridge_core::autostart::starts_in_the_tray(std::env::args()) {
                bridge_win_sys::show_message("Bridge", why);
            }
            return ExitCode::FAILURE;
        }
    };
    let left = demo.then(bridge_core::demo::clear_left_demo_data);
    let log = open_log(demo);
    bridge_core::log::start(log.log());
    log_panics(&log);
    let closing = Arc::new(Closing::new(Arc::clone(&log), alone.closing_notice()));
    if let Some(line) = left.as_ref().and_then(|left| {
        bridge_core::demo::left_folder_line(left, &bridge_core::demo::demo_data_dir())
    }) {
        bridge_core::log::write(Level::Info, Area::App, &line);
    }
    let demo_runner = demo.then(|| {
        let tale = bridge_core::demo::demo_tale(std::env::args());
        if tale == bridge_core::demo::DemoTale::Ready
            && let Err(why) = bridge_core::demo::prepare_demo_ready()
        {
            eprintln!("a demonstração não preparou o agente pronto: {why}");
        }
        bridge_core::demo::demo_runner(Computer::current(), demo_count, tale)
    });
    let agents = match &demo_runner {
        Some(runner) => agents::Agents::demo(runner.clone()),
        None => agents::Agents::logging_to(log.log()),
    };
    let in_setup = Arc::clone(&closing);
    let setup_log = Arc::clone(&log);
    let place = log_place::LogPlace::new(log.log(), home().as_deref().unwrap_or_default(), demo);
    let elo = if demo {
        elo::Elo::demo()
    } else {
        elo::Elo::real()
    };
    let link = elo.clone();
    let built = tauri::Builder::default()
        .setup(move |app| {
            let started = std::time::Instant::now();
            let data = if demo {
                bridge_core::demo::demo_data_dir()
            } else {
                match app.path().data_dir() {
                    Ok(data) => data,
                    Err(why) => {
                        let why = format!("A Bridge não achou a pasta de dados: {why}");
                        in_setup.begin(&why, Level::Error);
                        eprintln!("{why}");
                        app.handle().exit(1);
                        return Ok(());
                    }
                }
            };
            let log = setup_log.log();
            let settings_file = if demo {
                settings::SettingsFile::for_demo(data.clone(), demo_ask)
            } else {
                settings::SettingsFile::at(data.clone())
            };
            settings_file.speaks_at_opening(demo);
            if let Some(glass) = bridge_core::demo::demo_glass(std::env::args())
                && let Err(why) = settings_file.set_window_glass(glass)
            {
                eprintln!("a demonstração não gravou o vidro da janela: {why}");
            }
            let book = bridge_core::themes::ThemeBook::bundled();
            if let Some(id) = bridge_core::demo::demo_palette(std::env::args())
                && let Some(side) = book.theme(&id).map(|theme| theme.appearance)
                && let Err(why) = settings_file.set_theme(side, id)
            {
                eprintln!("a demonstração não gravou o tema: {why}");
            }
            if let Some(size) = bridge_core::demo::demo_text_size(std::env::args())
                && let Err(why) = settings_file.set_text_size(size)
            {
                eprintln!("a demonstração não gravou o tamanho do texto: {why}");
            }
            if let Some(motion) = bridge_core::demo::demo_motion(std::env::args())
                && let Err(why) = settings_file.set_motion(motion)
            {
                eprintln!("a demonstração não gravou o movimento: {why}");
            }
            let chosen = settings_file.window_glass();
            let glass = glass::GlassNow::at_opening(Computer::current(), chosen);
            let mut look = settings_file.first_look(&book);
            if let Some(theme) = bridge_core::demo::demo_theme(std::env::args()) {
                look.side = Some(match theme {
                    bridge_core::demo::DemoTheme::Light => bridge_core::themes::ThemeSide::Light,
                    bridge_core::demo::DemoTheme::Dark => bridge_core::themes::ThemeSide::Dark,
                });
            }
            let snap_watch = snap::SnapWatch::default();
            match window::open_main(app, demo, glass.in_use(), &look) {
                Ok(opened) => {
                    #[cfg(windows)]
                    if bridge_core::frame::draws_own_frame(Computer::current())
                        && let Err(why) = snap::attach(&opened, &snap_watch)
                    {
                        bridge_core::log::write(
                            Level::Error,
                            Area::App,
                            &bridge_core::frame::snap_missing_line(&why),
                        );
                    }
                    window::watch_page_start(app, opened);
                }
                Err(why) => {
                    in_setup.begin(&why, Level::Error);
                    eprintln!("{why}");
                    app.handle().exit(1);
                    return Ok(());
                }
            }
            bridge_core::log::write(
                Level::Info,
                Area::App,
                &bridge_core::window::opened_line(started.elapsed(), glass.in_use()),
            );
            close_on_signals(app.handle().clone(), in_setup);
            tray::start(app.handle(), demo);
            elo::start(app.handle(), &link, &data, demo, demo_approval);
            app.manage(snap_watch);
            app.manage(settings_file);
            app.manage(appearance::Themes(book));
            app.manage(glass);
            app.manage(erasing::MayErase(!demo));
            app.manage(settings::OpensWithWindows::new(Arc::clone(&log), demo));
            app.manage(match &demo_runner {
                Some(runner) => game_mode::WindowsGameMode::demo(
                    runner.clone(),
                    &data,
                    bridge_core::demo::wants_demo_free(std::env::args()),
                ),
                None => game_mode::WindowsGameMode::at(
                    &data,
                    log,
                    app.state::<agents::Agents>().sessions().clone(),
                ),
            });
            tray::refresh_mode(app.handle());
            app.manage(if demo {
                match bridge_core::demo::demo_history(&data, bridge_core::Stamp::now()) {
                    Ok(store) => history::History::demo(store),
                    Err(error) => {
                        eprintln!("a demonstração ficou sem histórico: {error}");
                        history::History::demo(bridge_core::HistoryStore::in_data_dir(&data))
                    }
                }
            } else {
                history::History::at(&data, Computer::current())
            });
            app.manage(bridge_core::ClaudeModels::at(
                data.join("KiwiBridge").join("models.json"),
            ));
            app.manage(bridge_core::OpenedPresets::at(
                data.join("KiwiBridge").join("opened-presets.json"),
            ));
            let bridge_folder = data.join("KiwiBridge");
            app.manage(notice::Notice::of(&app.config().identifier));
            app.manage(if demo {
                host::Host::demo()
            } else {
                let tray = app.handle().clone();
                let tells = app.handle().clone();
                host::Host::at(
                    &bridge_folder,
                    link.link(),
                    move || {
                        tray::refresh_others_soon(&tray);
                        notice::follow_soon(&tray);
                    },
                    move |used| notice::tell_use_soon(&tells, used),
                )
            });
            let here = Computer::current();
            let standard = bridge_folder.join("default-folder.json");
            let standard = if demo {
                bridge_core::DefaultFolder::for_demo(
                    standard,
                    here,
                    bridge_core::demo::demo_home(here).to_owned(),
                )
            } else {
                bridge_core::DefaultFolder::at(
                    standard,
                    here,
                    bridge_core::ClaudeHost::detect().home,
                )
            };
            let projects =
                bridge_core::ProjectFolders::at(bridge_folder.join("project-folders.json"));
            if demo {
                for (project, folder) in bridge_core::demo::projects_here(here) {
                    drop(projects.keep(None, project, &folder, &standard));
                }
            }
            app.manage(agents::Folders {
                projects,
                standard,
                opened: bridge_core::OpenedFolders::at(
                    bridge_folder.join("opened-folders.json"),
                    here,
                ),
            });
            app.manage(presets::Presets::at(data));
            let mac = mac_view::link(demo, link.link());
            app.manage(Arc::clone(&mac));
            tauri::async_runtime::spawn(async move { mac.watch_forever().await });
            if demo
                && let Some(window) = app.get_webview_window("main")
                && let Err(why) = window.set_focus()
            {
                eprintln!("não trouxe a janela da demonstração pra frente: {why}");
            }
            if demo_tray_ask {
                tray::ask_from_tray(app.handle());
            }
            if bridge_core::demo::wants_demo_tunnel(std::env::args()) {
                let hears: bridge_core::tunnel::Hears = Arc::new(|line| {
                    bridge_core::log::write(Level::Info, Area::App, line);
                });
                match std::env::current_exe().and_then(|exe| {
                    let folder = exe.parent().unwrap_or(&exe);
                    bridge_core::tunnel::Tunnel::open_to_weigh(folder, &hears)
                }) {
                    Ok(tunnel) => {
                        app.manage(std::sync::Mutex::new(tunnel));
                    }
                    Err(why) => eprintln!("a demonstração não abriu o túnel: {why}"),
                }
            }
            tray::answer_second_openings(app.handle(), alone);
            Ok(())
        })
        .on_page_load(|webview, payload| {
            let finished = matches!(payload.event(), PageLoadEvent::Finished);
            if !finished && let Some(started) = webview.try_state::<window::PageStarted>() {
                started.heard(webview.app_handle(), payload.url().as_str());
            }
            bridge_core::log::write(
                Level::Info,
                Area::App,
                &page_load_line(finished, payload.url().as_str()),
            );
        })
        .on_window_event(tray::on_window_event)
        .manage(Arc::clone(&closing))
        .manage(agents)
        .manage(place)
        .manage(elo)
        .manage(mac_moves::Moves::default())
        .manage(log_place::FontSaid::default())
        .manage(log_place::ThemeSaid::default())
        .manage(log_place::TextSaid::default())
        .manage(accent::AccentSaid::default())
        .manage(trace::TraceMode::from_args())
        .manage(window::PageStarted::default())
        .invoke_handler(tauri::generate_handler![
            accent::accent_colors,
            glass::glass_in_use,
            frame::window_action,
            frame::window_maximized,
            snap::window_snap_watch,
            glass::glass_choices,
            glass::choose_glass,
            this_computer,
            trace::trace_wanted,
            trace::trace_report,
            trace::trace_failed,
            sheets::sheets_forced,
            sheets::sheets_say,
            start_section,
            demo_start,
            start_sheet,
            demo_free,
            start_menu,
            demo_scroll_to,
            demo_computer,
            host::host_watch,
            host::host_wake,
            host::host_number,
            host::host_ask,
            host::host_cancel,
            host::host_typed,
            host::host_goes_on,
            host::host_opened_photo,
            host::host_watched,
            host::host_in_sight,
            host::host_accounts,
            host::host_logins,
            host::come_to_front,
            host::power_here,
            host::open_provider,
            presence::presence_is_missing,
            presence::confirm_presence,
            first_open,
            first_open_passage,
            agents::list_agents,
            agents::shell_status,
            agents::open_in_terminal,
            agents::go_to_terminal,
            agents::resume_agent,
            agents::send_message,
            agents::open_session,
            agents::new_session_name,
            agents::folder_choices,
            agents::default_folder,
            agents::choose_default_folder,
            agents::project_folders,
            agents::keep_project_folder,
            agents::forget_project_folder,
            game_mode::windows_mode,
            mac_view::mac_view,
            mac_view::look_at_mac,
            game_mode::switch_windows_mode,
            game_mode::end_the_day_on_both,
            game_mode::cancel_windows_mode,
            history::game_history,
            agents::end_confirmation,
            agents::end_agent,
            presets::preset_choices,
            presets::renew_models,
            presets::list_presets,
            presets::save_preset,
            presets::create_preset,
            presets::duplicate_preset,
            presets::reset_preset,
            presets::delete_preset,
            settings::read_settings,
            settings::choose_language,
            settings::set_accepts_warnings,
            settings::set_opens_with_windows,
            erasing::erase_here,
            tray::page_visibility,
            tray::tray_asks,
            notice::notices_are_off,
            notice::open_notice_settings,
            log_place::log_folder,
            log_place::page_font,
            log_place::page_theme,
            appearance::appearance,
            appearance::choose_mode,
            appearance::choose_theme,
            appearance::choose_text_size,
            appearance::choose_motion,
            log_place::page_text,
            log_place::open_log,
            home_road::home_road,
            home_road::home_ends,
            home_road::home_settles,
            home_road::home_joined,
            home_road::home_reopen,
            home_road::home_stop_telling,
            home_road::home_is_busy,
            elo::elo_state,
            elo::elo_key_state,
            elo::elo_register,
            elo::elo_remove_key,
            elo::elo_approvals,
            elo::elo_answer,
            mac_moves::mac_moves_offered,
            mac_moves::mac_move,
            mac_moves::mac_message,
            mac_moves::mac_start,
        ])
        .build(tauri::generate_context!());
    let app = match built {
        Ok(app) => app,
        Err(error) => {
            closing.begin(&format!("a Bridge não abriu: {error}"), Level::Error);
            closing.end();
            eprintln!("a Bridge não abriu: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut asked = false;
    let code = app.run_return(move |app, event| match event {
        tauri::RunEvent::ExitRequested { .. } => asked = true,
        tauri::RunEvent::Exit => {
            closing.begin(exit_reason(Computer::current(), asked), Level::Info);
            if let Some(host) = app.try_state::<host::Host>() {
                host.stop();
            }
            notice::leave(app);
            closing.end();
            if demo {
                log.release();
                let folder = bridge_core::demo::demo_data_dir();
                if let Err(why) = bridge_core::demo::forget_demo_data(&folder) {
                    eprintln!("não apaguei {}: {why}", folder.display());
                }
            }
        }
        _ => {}
    });
    u8::try_from(code).map_or(ExitCode::FAILURE, ExitCode::from)
}
