use bridge_core::Computer;
use bridge_core::autostart::{PageReport, starts_in_the_tray, wants_tray};
use bridge_core::glass::Glass;
use bridge_core::log::{self, Area, Level};
use bridge_core::themes::ThemeSide;
use bridge_core::window::{
    PAGE_START_LIMIT, PageStart, app_url, open_window, retried_line, start_or_kick,
};
use tauri::window::{Effect, EffectsBuilder};
use tauri::{App, Manager, WebviewWindow, WebviewWindowBuilder};

use crate::settings::FirstLook;

pub const MAIN: &str = "main";

pub fn starts_hidden(demo: bool) -> bool {
    let in_tray = starts_in_the_tray(std::env::args());
    in_tray && wants_tray(Computer::current(), demo, in_tray)
}

pub fn open_main(
    app: &App,
    demo: bool,
    glass: Option<Glass>,
    look: &FirstLook,
) -> Result<WebviewWindow, String> {
    let first_paint = look.sides.first_paint_script()?;
    let Some(config) = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == MAIN)
        .cloned()
    else {
        return Err(
            "A janela da Bridge não abriu: o tauri.conf.json não tem a janela main.".to_owned(),
        );
    };
    let hidden = starts_hidden(demo);
    let opened = open_window(
        || {
            let mut builder = WebviewWindowBuilder::from_config(app.handle(), &config)
                .map_err(|error| error.to_string())?
                .visible(!hidden)
                .initialization_script(first_paint.as_str())
                .theme(look.side.map(|side| match side {
                    ThemeSide::Dark => tauri::Theme::Dark,
                    ThemeSide::Light => tauri::Theme::Light,
                }));
            if demo {
                builder = builder.data_directory(bridge_core::demo::demo_webview_dir());
            }
            if let Some(effect) = glass.and_then(effect_of) {
                builder = builder
                    .transparent(true)
                    .no_redirection_bitmap(true)
                    .effects(EffectsBuilder::new().effect(effect).build());
            }
            builder.build().map_err(|error| error.to_string())
        },
        std::thread::sleep,
    )?;
    if opened.tries > 1 {
        log::write(Level::Info, Area::App, &retried_line(opened.tries));
    }
    Ok(opened.window)
}

const fn effect_of(glass: Glass) -> Option<Effect> {
    match glass {
        Glass::Mica => Some(Effect::Mica),
        Glass::Acrylic => Some(Effect::Acrylic),
        Glass::Nenhum => None,
    }
}

#[derive(Default)]
pub struct PageStarted(PageReport);

impl PageStarted {
    pub fn heard(&self) {
        self.0.heard();
    }
}

pub fn watch_page_start(app: &App, window: WebviewWindow) {
    let Some(started) = app.try_state::<PageStarted>() else {
        return;
    };
    let waiter = started.0.waiter();
    let https = app
        .config()
        .app
        .windows
        .iter()
        .find(|config| config.label == MAIN)
        .is_some_and(|config| config.use_https_scheme);
    let address = app_url(Computer::current(), https);
    tauri::async_runtime::spawn(async move {
        let outcome = start_or_kick(waiter, PAGE_START_LIMIT, || {
            let url = address.parse().map_err(|error| format!("{error}"))?;
            window.navigate(url).map_err(|error| error.to_string())
        })
        .await;
        if let Some(line) = outcome.line() {
            let level = match outcome {
                PageStart::KickFailed(_) => Level::Error,
                PageStart::Started | PageStart::Kicked => Level::Info,
            };
            log::write(level, Area::App, &line);
        }
    });
}
