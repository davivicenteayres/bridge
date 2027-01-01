use std::sync::{Mutex, MutexGuard, PoisonError};

use bridge_core::log::{self, Area, Level};
use bridge_core::waiting_notice::{NoticeStep, WaitingNotice};
use tauri::{AppHandle, Manager};

use crate::host::Host;
use crate::tray;

pub struct Notice {
    follows: Mutex<WaitingNotice>,
    #[cfg(windows)]
    screen: Mutex<bridge_win_sys::Notices>,
}

fn held<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Notice {
    #[cfg(windows)]
    pub fn of(app: &str) -> Self {
        Self {
            follows: Mutex::default(),
            screen: Mutex::new(bridge_win_sys::Notices::of(app)),
        }
    }

    #[cfg(not(windows))]
    pub fn of(_app: &str) -> Self {
        Self {
            follows: Mutex::default(),
        }
    }

    #[cfg(windows)]
    fn take(&self, step: NoticeStep, app: &AppHandle) -> Result<(), String> {
        use bridge_core::words::notices::waits;
        let mut screen = held(&self.screen);
        let done = match step {
            NoticeStep::Nothing => Ok(()),
            NoticeStep::TakesBack => screen.take_back(),
            NoticeStep::Tells(waits) => {
                if matches!(screen.are_on(), Ok(false)) {
                    log::write(
                        Level::Info,
                        Area::App,
                        "Um computador espera autorização, mas as notificações da Bridge estão desligadas no Windows: só a bandeja diz.",
                    );
                }
                let app = app.clone();
                let lasts = std::time::Duration::from_secs(waits.seconds_left);
                screen.show(waits::title(), waits::body(), lasts, move || {
                    let bridge = app.clone();
                    if let Err(why) = app.run_on_main_thread(move || tray::show(&bridge)) {
                        log::write(
                            Level::Error,
                            Area::App,
                            &format!("A notificação não abriu a janela: {why}"),
                        );
                    }
                })
            }
        };
        done.map_err(|why| why.message())
    }

    #[cfg(not(windows))]
    fn take(&self, _step: NoticeStep, _app: &AppHandle) -> Result<(), String> {
        Ok(())
    }

    #[cfg(windows)]
    fn are_off(&self) -> bool {
        matches!(held(&self.screen).are_on(), Ok(false))
    }

    #[cfg(not(windows))]
    const fn are_off(&self) -> bool {
        false
    }
}

fn follow(app: &AppHandle, is_leaving: bool) {
    let (Some(host), Some(notice)) = (app.try_state::<Host>(), app.try_state::<Notice>()) else {
        return;
    };
    let is_in_front = !is_leaving && tray::is_in_front(app);
    let mut follows = held(&notice.follows);
    let waits = host.waits().filter(|_| !is_leaving);
    if let Err(why) = notice.take(follows.follows(waits, is_in_front), app) {
        log::write(
            Level::Error,
            Area::App,
            &format!("A notificação de quem espera autorização falhou: {why}"),
        );
    }
}

pub fn follow_soon(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || follow(&app, false));
}

pub fn leave(app: &AppHandle) {
    follow(app, true);
}

#[tauri::command(async)]
pub fn notices_are_off(notice: tauri::State<'_, Notice>) -> bool {
    notice.are_off()
}

#[cfg(windows)]
#[tauri::command]
pub fn open_notice_settings() -> Result<(), String> {
    bridge_win_sys::open_notice_settings().map_err(|why| {
        bridge_core::words::settings::settings_windows::notices_not_opened(&why.to_string())
    })
}

#[cfg(not(windows))]
#[tauri::command]
pub fn open_notice_settings() -> Result<(), String> {
    Err(bridge_core::words::settings::settings_windows::notices_only_windows().to_owned())
}
