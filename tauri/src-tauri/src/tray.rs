use std::sync::atomic::{AtomicBool, Ordering};

use bridge_core::Computer;
use bridge_core::autostart::{
    CloseAction, on_window_close, page_line, starts_in_the_tray, wants_tray,
};
use bridge_core::instance::Alone;
use bridge_core::log::{self, Area, Level};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, State, Webview, WebviewWindow, Window, WindowEvent};

const WINDOW: &str = "main";
const OPEN: &str = "abrir";
const QUIT: &str = "sair";

#[derive(Default)]
pub struct Tray(AtomicBool);

#[derive(Default)]
pub struct PageHidden(AtomicBool);

#[tauri::command]
pub fn page_visibility(app: AppHandle, seen: State<'_, PageHidden>, hidden: bool) {
    if seen.0.swap(hidden, Ordering::Relaxed) != hidden {
        log::write(Level::Info, Area::App, page_line(hidden));
    }
    if !hidden {
        crate::build_alert::page_seen(&app);
    }
}

pub fn show(app: &AppHandle) {
    let Some(window) = app.get_webview_window(WINDOW) else {
        return;
    };
    let page: &Webview = window.as_ref();
    let steps = [
        page.show(),
        window.show(),
        window.unminimize(),
        window.set_focus(),
    ];
    if let Some(error) = steps.into_iter().find_map(Result::err) {
        log::write(
            Level::Error,
            Area::App,
            &format!("Não deu pra trazer a janela da Bridge pra frente: {error}"),
        );
    }
}

fn hide(window: &WebviewWindow) -> tauri::Result<()> {
    let page: &Webview = window.as_ref();
    if let Err(error) = page.hide() {
        log::write(
            Level::Error,
            Area::App,
            &format!("A janela foi escondida, mas a página segue rodando: {error}"),
        );
    }
    window.hide()
}

fn install(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, OPEN, "Abrir a Bridge", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, "Sair", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    let mut tray = TrayIconBuilder::with_id("bridge")
        .tooltip("Bridge")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            OPEN => show(app),
            QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

pub fn start(app: &AppHandle, demo: bool) {
    let wanted = wants_tray(
        Computer::current(),
        demo,
        starts_in_the_tray(std::env::args()),
    );
    let has_tray = wanted
        && match install(app) {
            Ok(()) => true,
            Err(error) => {
                log::write(
                    Level::Error,
                    Area::App,
                    &format!(
                        "Não deu pra criar o ícone da bandeja: {error}. Fechar a janela fecha a Bridge."
                    ),
                );
                false
            }
        };
    app.manage(Tray(AtomicBool::new(has_tray)));
    app.manage(PageHidden::default());
    if has_tray
        && starts_in_the_tray(std::env::args())
        && let Some(window) = app.get_webview_window(WINDOW)
    {
        let hidden = hide(&window);
        let (level, line) = match hidden {
            Ok(()) => (
                Level::Info,
                "Abriu com o Windows, sem janela: a Bridge está na bandeja.".to_owned(),
            ),
            Err(error) => (
                Level::Error,
                format!("Abriu com o Windows, mas não deu pra esconder a janela: {error}"),
            ),
        };
        log::write(level, Area::App, &line);
    }
}

pub fn answer_second_openings(app: &AppHandle, alone: Alone) {
    let first = app.clone();
    let trouble = alone.on_second(move || {
        log::write(
            Level::Info,
            Area::App,
            "Abriram a Bridge de novo: a janela desta voltou.",
        );
        show(&first);
        crate::build_alert::after_second_opening(&first);
    });
    if let Some(why) = trouble {
        log::write(Level::Error, Area::App, &why);
    }
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    let has_tray = window
        .try_state::<Tray>()
        .is_some_and(|tray| tray.0.load(Ordering::Relaxed));
    if on_window_close(Computer::current(), has_tray) == CloseAction::Hide {
        api.prevent_close();
        match window.app_handle().get_webview_window(WINDOW) {
            Some(main) => hide(&main).ok(),
            None => window.hide().ok(),
        };
        log::write(
            Level::Info,
            Area::App,
            "Janela fechada: a Bridge segue na bandeja.",
        );
    }
}
