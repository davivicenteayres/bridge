use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use bridge_core::Computer;
use bridge_core::autostart::{
    CloseAction, PageReport, PageWaiter, on_window_close, page_line, starts_in_the_tray, wants_tray,
};
use bridge_core::instance::Alone;
use bridge_core::log::{self, Area, Level, exit_reason};
use bridge_core::tray_menu::{TrayAsk, TrayAskMessage, TrayAsks, quit_text};
use tauri::ipc::Channel;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, State, Webview, WebviewWindow, Window, WindowEvent, Wry};

use crate::closing::Closing;
use crate::game_mode::WindowsGameMode;
use crate::host::Host;

const WINDOW: &str = "main";
const OPEN: &str = "abrir";
const MODE: &str = "modo";
const QUIT: &str = "sair";

#[derive(Default)]
pub struct Tray(AtomicBool);

#[derive(Default)]
pub struct PageHidden {
    hidden: AtomicBool,
    report: PageReport,
}

impl PageHidden {
    pub fn waiter(&self) -> PageWaiter {
        self.report.waiter()
    }
}

#[derive(Default)]
pub struct ModeItem(Mutex<Option<MenuItem<Wry>>>);

#[derive(Default)]
pub struct QuitItem(Mutex<Option<MenuItem<Wry>>>);

#[derive(Default)]
pub struct Asks(Mutex<TrayAsks<Channel<TrayAskMessage>>>);

fn send_ask(screen: &Channel<TrayAskMessage>, message: TrayAskMessage) -> bool {
    screen.send(message).is_ok()
}

#[tauri::command]
pub fn tray_asks(asks: State<'_, Asks>, on_ask: Channel<TrayAskMessage>) {
    asks.0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .listen(on_ask, send_ask);
}

fn current_ask(app: &AppHandle) -> Option<TrayAsk> {
    let game = app.try_state::<WindowsGameMode>()?;
    Some(TrayAsk::for_mode(&game.current()))
}

pub fn refresh_mode(app: &AppHandle) {
    let Some(ask) = current_ask(app) else {
        return;
    };
    let item = app.try_state::<ModeItem>().and_then(|item| {
        item.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    });
    if let Some(item) = item
        && let Err(error) = item.set_text(ask.item_text())
    {
        log::write(
            Level::Error,
            Area::App,
            &format!("Não deu pra trocar o item do modo na bandeja: {error}"),
        );
    }
}

fn refresh_quit(app: &AppHandle) {
    let answers = app
        .try_state::<Host>()
        .is_some_and(|host| host.answers_others());
    let item = app.try_state::<QuitItem>().and_then(|item| {
        item.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    });
    if let Some(item) = item
        && let Err(error) = item.set_text(quit_text(answers))
    {
        log::write(
            Level::Error,
            Area::App,
            &format!("Não deu pra trocar o item Sair da bandeja: {error}"),
        );
    }
}

pub fn ask_from_tray(app: &AppHandle) {
    let Some(ask) = current_ask(app) else {
        return;
    };
    show(app);
    log::write(
        Level::Info,
        Area::App,
        &format!("Pela bandeja: {}.", ask.item_text()),
    );
    if let Some(asks) = app.try_state::<Asks>() {
        asks.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .ask(ask, send_ask);
    }
    refresh_mode(app);
}

#[tauri::command]
pub fn page_visibility(app: AppHandle, seen: State<'_, PageHidden>, hidden: bool) {
    if seen.hidden.swap(hidden, Ordering::Relaxed) != hidden {
        log::write(Level::Info, Area::App, page_line(hidden));
    }
    seen.report.heard();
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

fn begin_closing(app: &AppHandle) {
    if let Some(closing) = app.try_state::<Arc<Closing>>() {
        closing.begin(exit_reason(Computer::current(), true), Level::Info);
    }
}

fn install(app: &AppHandle) -> tauri::Result<(MenuItem<Wry>, MenuItem<Wry>)> {
    let open = MenuItem::with_id(app, OPEN, "Abrir a Bridge", true, None::<&str>)?;
    let mode = MenuItem::with_id(app, MODE, TrayAsk::Free.item_text(), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, quit_text(false), true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &mode, &quit])?;
    let mut tray = TrayIconBuilder::with_id("bridge")
        .tooltip("Bridge")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            OPEN => show(app),
            MODE => ask_from_tray(app),
            QUIT => {
                begin_closing(app);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button,
                button_state,
                ..
            } = event
            {
                match (button, button_state) {
                    (MouseButton::Left, MouseButtonState::Up) => show(tray.app_handle()),
                    (MouseButton::Right, MouseButtonState::Down) => {
                        refresh_mode(tray.app_handle());
                        refresh_quit(tray.app_handle());
                    }
                    _ => {}
                }
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok((mode, quit))
}

pub fn start(app: &AppHandle, demo: bool) {
    let wanted = wants_tray(
        Computer::current(),
        demo,
        starts_in_the_tray(std::env::args()),
    );
    let mode_item = ModeItem::default();
    let quit_item = QuitItem::default();
    let has_tray = wanted
        && match install(app) {
            Ok((mode, quit)) => {
                *mode_item.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(mode);
                *quit_item.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(quit);
                true
            }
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
    app.manage(mode_item);
    app.manage(quit_item);
    app.manage(Asks::default());
    if wanted && !has_tray && starts_in_the_tray(std::env::args()) {
        show(app);
    }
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
    let trouble = alone.on_second(move |answer| {
        let app = first.clone();
        let asked = first.run_on_main_thread(move || {
            if app
                .try_state::<Arc<Closing>>()
                .is_some_and(|closing| closing.has_begun())
            {
                return;
            }
            show(&app);
            if let Err(why) = answer.tell() {
                log::write(
                    Level::Error,
                    Area::App,
                    &format!("Não deu pra responder à Bridge que chamou esta: {why}"),
                );
            }
            log::write(
                Level::Info,
                Area::App,
                "Abriram a Bridge de novo: a janela desta voltou.",
            );
            crate::build_alert::after_second_opening(&app);
        });
        if let Err(why) = asked {
            log::write(
                Level::Error,
                Area::App,
                &format!("Abriram a Bridge de novo, e a janela desta não foi chamada: {why}"),
            );
        }
    });
    if let Some(why) = trouble {
        log::write(Level::Error, Area::App, &why);
    }
}

static MINIMIZED: AtomicBool = AtomicBool::new(false);
static WANTS_FOCUS: AtomicBool = AtomicBool::new(false);

fn give_focus_back(window: &Window) {
    if !WANTS_FOCUS.load(Ordering::Relaxed) || !window.is_focused().unwrap_or(false) {
        return;
    }
    WANTS_FOCUS.store(false, Ordering::Relaxed);
    let Some(main) = window.app_handle().get_webview_window(WINDOW) else {
        return;
    };
    let page: &Webview = main.as_ref();
    if let Err(error) = page.set_focus() {
        log::write(
            Level::Error,
            Area::App,
            &format!("A janela voltou, mas o teclado não voltou pra página: {error}"),
        );
    }
}

fn follow_minimize(window: &Window) {
    let minimized = window.is_minimized().unwrap_or(false);
    if MINIMIZED.swap(minimized, Ordering::Relaxed) == minimized {
        return;
    }
    let Some(main) = window.app_handle().get_webview_window(WINDOW) else {
        return;
    };
    let page: &Webview = main.as_ref();
    let done = if minimized { page.hide() } else { page.show() };
    WANTS_FOCUS.store(!minimized, Ordering::Relaxed);
    if let Err(error) = done {
        log::write(
            Level::Error,
            Area::App,
            &format!("A página não acompanhou a janela minimizada ou de volta: {error}"),
        );
    }
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if matches!(event, WindowEvent::Resized(_)) {
        follow_minimize(window);
    }
    if matches!(event, WindowEvent::Resized(_) | WindowEvent::Focused(true)) {
        give_focus_back(window);
    }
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
    } else {
        begin_closing(window.app_handle());
    }
}
