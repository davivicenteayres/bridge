use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use bridge_core::agents::ParkedRead;
use bridge_core::demo;
use bridge_core::log::{BridgeLog, LoggingRunner};
use bridge_core::sessions::Sessions;
use bridge_core::{
    ClaudeHost, CommandRunner, Computer, GameMode, HistoryStore, ModeEvent, ModeTarget,
    ParkedStore, ProcessRunner, SeatKeeper, WindowsMode, find_kiwi,
};
use tauri::ipc::Channel;
use tauri::{AppHandle, State};

pub struct WindowsGameMode {
    mode: GameMode,
    running: Mutex<Option<Arc<AtomicBool>>>,
}

impl WindowsGameMode {
    pub fn at(data_dir: &Path, log: Arc<BridgeLog>) -> Self {
        let runner: Arc<dyn CommandRunner> = Arc::new(LoggingRunner::new(ProcessRunner, log));
        let sessions = Sessions::new(ClaudeHost::detect(), runner.clone());
        let seats = SeatKeeper::new(runner, find_kiwi(Computer::Windows));
        Self::with(GameMode::new(
            sessions,
            seats,
            ParkedStore::windows_in(data_dir),
            Some(HistoryStore::in_data_dir(data_dir)),
        ))
    }

    pub fn demo(runner: Arc<dyn CommandRunner>, data_dir: &Path, freeing: bool) -> Self {
        let mode = demo::demo_game_mode(Computer::current(), runner, data_dir);
        Self::with(if freeing {
            mode.with_timing(demo::DEMO_FREE_TIMING)
        } else {
            mode
        })
    }

    pub fn current(&self) -> WindowsMode {
        self.mode.mode()
    }

    pub fn parked(&self) -> ParkedRead {
        bridge_core::agents::parked_on(Computer::current(), || self.mode.store().load())
    }

    const fn with(mode: GameMode) -> Self {
        Self {
            mode,
            running: Mutex::new(None),
        }
    }

    fn start(&self) -> Result<Running<'_>, String> {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        if running.is_some() {
            return Err("O Windows já está trocando de estado. Espere terminar.".to_owned());
        }
        let cancel = Arc::new(AtomicBool::new(false));
        *running = Some(cancel.clone());
        Ok(Running {
            owner: self,
            cancel,
        })
    }
}

struct Running<'a> {
    owner: &'a WindowsGameMode,
    cancel: Arc<AtomicBool>,
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        *self
            .owner
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
    }
}

fn only_windows() -> Result<(), String> {
    if Computer::current() == Computer::Windows {
        Ok(())
    } else {
        Err("Só a Bridge do Windows libera e religa o próprio Windows.".to_owned())
    }
}

#[tauri::command]
pub fn windows_mode(game: State<'_, WindowsGameMode>) -> Result<WindowsMode, String> {
    only_windows()?;
    Ok(game.mode.mode())
}

#[tauri::command]
pub async fn switch_windows_mode(
    app: AppHandle,
    game: State<'_, WindowsGameMode>,
    target: String,
    on_event: Channel<ModeEvent>,
) -> Result<bool, String> {
    only_windows()?;
    let target =
        ModeTarget::parse(&target).ok_or_else(|| format!("Pedido desconhecido: {target}"))?;
    let running = game.start()?;
    let ok = game
        .mode
        .switch(target, &running.cancel, &|event| {
            if let Err(error) = on_event.send(event) {
                // The window that asked may have closed; the switch goes on and the journal keeps the truth.
                drop(error);
            }
        })
        .await;
    drop(running);
    crate::tray::refresh_mode(&app);
    Ok(ok)
}

#[tauri::command]
pub fn cancel_windows_mode(game: State<'_, WindowsGameMode>) -> bool {
    game.running
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .is_some_and(|cancel| {
            cancel.store(true, Ordering::SeqCst);
            true
        })
}
