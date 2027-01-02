#[cfg(windows)]
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
#[cfg(windows)]
use std::time::Duration;
use std::time::{SystemTime, UNIX_EPOCH};

use bridge_core::host_keeper::Value;
use bridge_core::log::{self, Area, Level};
use bridge_core::use_notice::{Tells, tells};
use bridge_core::waiting_notice::{NoticeStep, WaitingNotice};
use tauri::{AppHandle, Manager};

use crate::host::Host;
use crate::tray;

#[cfg(windows)]
const THREE_DAYS: Duration = Duration::from_secs(3 * 24 * 60 * 60);
#[cfg(windows)]
const TAG: usize = 16;

pub struct Notice {
    follows: Mutex<WaitingNotice>,
    opened_at: u64,
    #[cfg(windows)]
    app: String,
    #[cfg(windows)]
    screen: Mutex<bridge_win_sys::Notices>,
    #[cfg(windows)]
    uses: Mutex<HashMap<String, bridge_win_sys::Notices>>,
}

fn now() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |now| now.as_secs())
}

fn held<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Notice {
    #[cfg(windows)]
    pub fn of(app: &str) -> Self {
        Self {
            follows: Mutex::default(),
            opened_at: now(),
            app: app.to_owned(),
            screen: Mutex::new(bridge_win_sys::Notices::of(app, "waits")),
            uses: Mutex::default(),
        }
    }

    #[cfg(not(windows))]
    pub fn of(_app: &str) -> Self {
        Self {
            follows: Mutex::default(),
            opened_at: now(),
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
                let lasts = Duration::from_secs(waits.seconds_left);
                screen.show(waits::title(), waits::body(), lasts, move || {
                    open_window(&app)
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
    fn tell_use(&self, told: &Tells, app: &AppHandle) -> Result<bool, String> {
        use bridge_core::words::uses::used_notice;
        let mut uses = held(&self.uses);
        let tag: String = told.machine.chars().take(TAG).collect();
        let screen = uses
            .entry(told.machine.clone())
            .or_insert_with(|| bridge_win_sys::Notices::of(&self.app, &tag));
        if matches!(screen.are_on(), Ok(false)) {
            return Ok(false);
        }
        let (app, machine) = (app.clone(), told.machine.clone());
        let shown = screen.show(&told.title, used_notice::body(), THREE_DAYS, move || {
            show_use(&app, &machine);
        });
        shown.map(|()| true).map_err(|why| why.message())
    }

    #[cfg(not(windows))]
    fn tell_use(&self, _told: &Tells, _app: &AppHandle) -> Result<bool, String> {
        Ok(false)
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

#[cfg(windows)]
fn open_window(app: &AppHandle) {
    let bridge = app.clone();
    if let Err(why) = app.run_on_main_thread(move || tray::show(&bridge)) {
        log::write(
            Level::Error,
            Area::App,
            &format!("A notificação não abriu a janela: {why}"),
        );
    }
}

#[cfg(windows)]
fn show_use(app: &AppHandle, machine: &str) {
    if let Some(host) = app.try_state::<Host>() {
        host.shows_use(machine);
    }
    open_window(app);
}

fn failed(why: &str) {
    log::write(
        Level::Error,
        Area::App,
        &format!("Uma notificação falhou: {why}"),
    );
}

fn tell_use(app: &AppHandle, used: &Value) {
    let (Some(host), Some(notice)) = (app.try_state::<Host>(), app.try_state::<Notice>()) else {
        return;
    };
    let Some(told) = tells(used, tray::is_in_front(app), notice.opened_at) else {
        return;
    };
    match notice.tell_use(&told, app) {
        Ok(true) => host.told_of_use(&told.machine),
        Ok(false) => {}
        Err(why) => failed(&why),
    }
}

pub fn tell_use_soon(app: &AppHandle, used: &Value) {
    let (app, used) = (app.clone(), used.clone());
    std::thread::spawn(move || tell_use(&app, &used));
}

fn follow(app: &AppHandle, is_leaving: bool) {
    let (Some(host), Some(notice)) = (app.try_state::<Host>(), app.try_state::<Notice>()) else {
        return;
    };
    let is_in_front = !is_leaving && tray::is_in_front(app);
    let mut follows = held(&notice.follows);
    let waits = host.waits().filter(|_| !is_leaving);
    if let Err(why) = notice.take(follows.follows(waits, is_in_front), app) {
        failed(&why);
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
