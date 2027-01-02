use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use bridge_core::awake::{Awake, Power};
use bridge_core::elo::EloLink;
use bridge_core::host_keeper::Value;
use bridge_core::host_keeper::{HostKeeper, Pace, Told, Unasked, beside};
use bridge_core::host_page::Accounts;
use bridge_core::log::{self, Area, Level};
use bridge_core::tray_menu::{Answering, Leaving, Others};
use bridge_core::waiting_notice::Waits;
use bridge_core::{ProcessRunner, erasing, host_logins};
use tauri::State;
use tauri::ipc::Channel;

const MOST_KEPT: usize = 256;

#[derive(Default)]
struct Screen {
    channel: Option<Channel<Told>>,
    kept: Vec<Told>,
}

#[cfg(windows)]
use bridge_win_sys::open_page;

#[cfg(not(windows))]
fn open_page(_: &str) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

#[cfg(windows)]
#[tauri::command]
pub fn power_here() -> &'static str {
    use bridge_win_sys::PowerSource;
    match bridge_win_sys::power_source() {
        PowerSource::NoBattery => "noBattery",
        PowerSource::PluggedIn => "pluggedIn",
        PowerSource::OnBattery => "onBattery",
    }
}

#[cfg(not(windows))]
#[tauri::command]
pub const fn power_here() -> &'static str {
    "noBattery"
}

#[derive(Default)]
struct Plug {
    #[cfg(windows)]
    held: Option<bridge_win_sys::StaysAwake>,
}

#[cfg(windows)]
impl Power for Plug {
    fn is_plugged_in(&self) -> bool {
        bridge_win_sys::power_source() != bridge_win_sys::PowerSource::OnBattery
    }

    fn hold(&mut self, reason: &str) -> bool {
        match bridge_win_sys::StaysAwake::new(reason) {
            Ok(held) => {
                self.held = Some(held);
                log::write(Level::Info, Area::App, reason);
                true
            }
            Err(why) => {
                log::write(Level::Error, Area::App, &format!("PowerSetRequest: {why}"));
                false
            }
        }
    }

    fn release(&mut self) {
        self.held = None;
    }
}

#[cfg(not(windows))]
impl Power for Plug {
    fn is_plugged_in(&self) -> bool {
        false
    }

    fn hold(&mut self, _: &str) -> bool {
        false
    }

    fn release(&mut self) {}
}

fn opened(told: Told) -> Told {
    match told {
        Told::Opens { errand, ref url } => match open_page(url) {
            Ok(()) => told,
            Err(why) => {
                log::write(
                    Level::Error,
                    Area::Elo,
                    &format!("a página do login não abriu: {why}"),
                );
                Told::PageRefused { errand }
            }
        },
        _ => told,
    }
}

impl Screen {
    fn hear(&mut self, told: Told) {
        match &self.channel {
            Some(channel) => {
                if let Err(why) = channel.send(told) {
                    eprintln!("a tela não ouviu o bridge-host: {why}");
                }
            }
            None if self.kept.len() < MOST_KEPT => self.kept.push(told),
            None => {}
        }
    }

    fn watch(&mut self, channel: Channel<Told>) {
        self.channel = Some(channel);
        for told in std::mem::take(&mut self.kept) {
            self.hear(told);
        }
    }
}

fn wakes(keeper: &Arc<HostKeeper>, bridge_folder: &Path, beside_us: &Path) {
    let data = bridge_folder.parent();
    if !data.is_some_and(erasing::has_a_rest) {
        keeper.wake();
        return;
    }
    let (keeper, folder) = (Arc::clone(keeper), beside_us.to_owned());
    tauri::async_runtime::spawn(async move {
        erasing::end_the_rest(&ProcessRunner, &folder).await;
        keeper.wake();
    });
}

fn held(screen: &Mutex<Screen>) -> MutexGuard<'_, Screen> {
    screen.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Host {
    keeper: Option<Arc<HostKeeper>>,
    screen: Arc<Mutex<Screen>>,
    has_accounts: bool,
    answering: Arc<Answering>,
}

impl Host {
    pub fn demo() -> Self {
        Self {
            keeper: None,
            screen: Arc::default(),
            has_accounts: false,
            answering: Arc::default(),
        }
    }

    pub fn at(
        bridge_folder: &Path,
        home: Arc<EloLink>,
        changed: impl Fn() + Send + Sync + 'static,
        used: impl Fn(&Value) + Send + Sync + 'static,
    ) -> Self {
        let screen = Arc::<Mutex<Screen>>::default();
        let answering = Arc::<Answering>::default();
        let program = std::env::current_exe().ok();
        let accounts = option_env!("KIWIBRIDGE_ACCOUNTS").and_then(Accounts::new);
        let has_accounts = accounts.is_some();
        if !has_accounts {
            home.we_are(None);
        }
        let keeper = program.as_deref().and_then(Path::parent).map(|beside_us| {
            let says = Arc::new(|line: &str| log::write(Level::Info, Area::Elo, line));
            let open = beside(beside_us.to_owned(), says);
            let hears = Arc::clone(&screen);
            let answers = Arc::clone(&answering);
            let awake = Awake::new(Plug::default());
            let folder = bridge_folder.join("computers");
            let keeper = HostKeeper::new(folder, Pace::default(), open, accounts, move |told| {
                if let Told::You(you) = &told {
                    home.we_are(you["machine"].as_str());
                }
                if let Told::Used(one) = &told {
                    used(one);
                }
                awake.hear(&told);
                if answers.hear(&told) {
                    changed();
                }
                let told = opened(told);
                held(&hears).hear(told);
            });
            let keeper = Arc::new(keeper);
            wakes(&keeper, bridge_folder, beside_us);
            keeper
        });
        Self {
            keeper,
            screen,
            has_accounts,
            answering,
        }
    }

    pub fn keeper(&self) -> Option<Arc<HostKeeper>> {
        self.keeper.clone()
    }

    pub fn leaving(&self, was_told: bool) -> Leaving {
        self.answering.leaving(was_told)
    }

    pub fn others(&self) -> Others {
        self.answering.says()
    }

    pub fn waits(&self) -> Option<Waits> {
        self.answering.waits()
    }

    pub fn told_of_use(&self, machine: &str) {
        if let Some(keeper) = &self.keeper {
            keeper.told_of_use(machine);
        }
    }

    #[cfg(windows)]
    pub fn shows_use(&self, machine: &str) {
        let machine = machine.to_owned();
        held(&self.screen).hear(Told::ShowsUse { machine });
    }

    pub fn stop(&self) {
        if let Some(keeper) = &self.keeper {
            keeper.stop();
        }
    }
}

#[tauri::command]
pub fn host_watch(host: State<'_, Host>, on_event: Channel<Told>) {
    held(&host.screen).watch(on_event);
}

#[tauri::command]
pub fn host_wake(host: State<'_, Host>) {
    if let Some(keeper) = &host.keeper {
        keeper.wake();
    }
}

#[tauri::command]
pub fn host_number(host: State<'_, Host>) -> Result<u64, Unasked> {
    let keeper = host.keeper.as_ref().ok_or(Unasked::NotOpen)?;
    Ok(keeper.number())
}

#[tauri::command]
pub async fn host_ask(host: State<'_, Host>, errand: u64, what: Value) -> Result<(), Unasked> {
    let keeper = Arc::clone(host.keeper.as_ref().ok_or(Unasked::NotOpen)?);
    let asked = tauri::async_runtime::spawn_blocking(move || keeper.ask(errand, &what));
    asked.await.unwrap_or(Err(Unasked::NotOpen))
}

#[tauri::command]
pub fn host_cancel(host: State<'_, Host>, errand: u64) {
    if let Some(keeper) = &host.keeper {
        keeper.cancel(errand);
    }
}

#[tauri::command]
pub fn host_typed(host: State<'_, Host>, errand: u64, number: String) -> Result<(), Unasked> {
    let keeper = host.keeper.as_ref().ok_or(Unasked::NotOpen)?;
    keeper.typed(errand, &number)
}

#[tauri::command]
pub fn host_goes_on(host: State<'_, Host>, errand: u64) {
    if let Some(keeper) = &host.keeper {
        keeper.goes_on(errand);
    }
}

#[tauri::command]
pub fn host_opened_photo(
    host: State<'_, Host>,
    number: u64,
    pixels: Option<String>,
) -> Result<(), Unasked> {
    let keeper = host.keeper.as_ref().ok_or(Unasked::NotOpen)?;
    keeper.opened_photo(number, pixels.as_deref())
}

#[tauri::command]
pub fn host_watched(host: State<'_, Host>, is_watched: bool) {
    if let Some(keeper) = &host.keeper {
        keeper.watch(is_watched);
    }
}

#[tauri::command]
pub fn host_in_sight(host: State<'_, Host>, is_in_sight: bool) {
    if let Some(keeper) = &host.keeper {
        keeper.in_sight(is_in_sight);
    }
}

#[tauri::command]
pub fn host_accounts(host: State<'_, Host>) -> bool {
    host.has_accounts && host.keeper.is_some()
}

#[tauri::command]
pub async fn host_logins(
    host: State<'_, Host>,
    on_told: Channel<Vec<&'static str>>,
) -> Result<(), ()> {
    let program = std::env::current_exe().ok();
    if let Some(folder) = program.as_deref().and_then(Path::parent)
        && host.has_accounts
    {
        host_logins::ask(&ProcessRunner, folder, move |logins| {
            drop(on_told.send(logins));
        })
        .await;
    }
    Ok(())
}

#[tauri::command]
pub fn come_to_front(app: tauri::AppHandle) {
    crate::tray::show(&app);
}

#[tauri::command]
pub fn open_provider(with: &str) -> Result<(), String> {
    let page = match with {
        "github" => "https://github.com/settings/security",
        "google" => "https://myaccount.google.com/security",
        _ => return Err("não conheço essa conta.".to_owned()),
    };
    open_page(page).map_err(|why| why.to_string())
}
