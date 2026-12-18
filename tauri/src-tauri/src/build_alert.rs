use std::sync::{Arc, Mutex, PoisonError};

use bridge_core::log::{self, Area, Level};
use bridge_core::mac_view::{ALERT_TITLE, BuildAlert, MacLink};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_notification::NotificationExt;

const TAP: &str = "tap";

#[derive(Default)]
pub struct BuildFocus {
    page: Mutex<Option<Channel<String>>>,
    waiting: Mutex<Option<String>>,
}

impl BuildFocus {
    fn go_to(&self, request: String) {
        let page = self
            .page
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let sent = page.is_some_and(|page| page.send(request.clone()).is_ok());
        if !sent {
            *self.waiting.lock().unwrap_or_else(PoisonError::into_inner) = Some(request);
        }
    }
}

#[tauri::command]
pub fn watch_build_focus(
    focus: State<'_, BuildFocus>,
    on_focus: Channel<String>,
) -> Option<String> {
    *focus.page.lock().unwrap_or_else(PoisonError::into_inner) = Some(on_focus);
    focus
        .waiting
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
}

fn focus(app: &AppHandle, request: String) {
    crate::tray::show(app);
    if let Some(focus) = app.try_state::<BuildFocus>() {
        focus.go_to(request);
    }
}

fn notify(app: &AppHandle, alert: &BuildAlert) {
    let shown = app
        .notification()
        .builder()
        .id(alert.id)
        .title(ALERT_TITLE)
        .body(&alert.body)
        .show();
    match shown {
        Ok(()) => log::write(
            Level::Info,
            Area::Pedidos,
            &format!("Aviso do pedido de build {} na tela.", alert.request),
        ),
        Err(error) => log::write(
            Level::Error,
            Area::Pedidos,
            &format!(
                "Não deu pra avisar o pedido de build {}: {error}. Ele segue na aba Pedidos.",
                alert.request
            ),
        ),
    }
}

pub fn start(app: &AppHandle, mac: &Arc<MacLink>, demo: bool, demo_alert: bool) {
    app.manage(BuildFocus::default());
    if !demo {
        let clicked = app.clone();
        let link = Arc::clone(mac);
        let listening = app.notification().on_action(move |performed| {
            if performed.action_id() != TAP {
                return;
            }
            let request = performed
                .notification()
                .and_then(|shown| link.clicked(shown.id()));
            if let Some(request) = request {
                focus(&clicked, request);
            } else {
                crate::tray::show(&clicked);
            }
        });
        if let Err(error) = listening {
            log::write(
                Level::Error,
                Area::Pedidos,
                &format!("O clique no aviso de build não vai abrir a aba Pedidos: {error}"),
            );
        }
    }
    let alerting = app.clone();
    let watching = Arc::clone(mac);
    let demo_link = Arc::clone(mac);
    tauri::async_runtime::spawn(async move {
        let alert = move |fresh: BuildAlert| {
            if !demo {
                notify(&alerting, &fresh);
            } else if demo_alert {
                log::write(
                    Level::Info,
                    Area::Pedidos,
                    &format!(
                        "Demonstração: o aviso do pedido {} foi clicado.",
                        fresh.request
                    ),
                );
                let request = demo_link.clicked(fresh.id).unwrap_or(fresh.request);
                focus(&alerting, request);
            }
        };
        watching.watch_forever(&alert).await;
    });
}

pub fn after_second_opening(app: &AppHandle) {
    let Some(link) = app.try_state::<Arc<MacLink>>() else {
        return;
    };
    if let Some(request) = link.unseen_build() {
        log::write(
            Level::Info,
            Area::Pedidos,
            &format!(
                "Abriram a Bridge com o pedido de build {request} esperando: vai pra aba Pedidos."
            ),
        );
        focus(app, request);
    }
}

pub fn page_seen(app: &AppHandle) {
    if let Some(link) = app.try_state::<Arc<MacLink>>() {
        link.builds_seen();
    }
}
