use bridge_core::Computer;
use bridge_core::autostart::{starts_in_the_tray, wants_tray};
use bridge_core::glass::Glass;
use bridge_core::log::{self, Area, Level};
use bridge_core::window::{open_window, retried_line};
use tauri::window::{Effect, EffectsBuilder};
use tauri::{App, WebviewWindow, WebviewWindowBuilder};

pub const MAIN: &str = "main";

pub fn starts_hidden(demo: bool) -> bool {
    let in_tray = starts_in_the_tray(std::env::args());
    in_tray && wants_tray(Computer::current(), demo, in_tray)
}

pub fn open_main(app: &App, demo: bool, glass: Option<Glass>) -> Result<WebviewWindow, String> {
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
                .visible(!hidden);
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
