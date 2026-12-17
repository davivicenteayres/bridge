use std::path::Path;

use bridge_core::{Computer, HistoryScreen, HistoryStore, ParkedStore, Stamp, read_history};
use tauri::State;

pub struct History {
    store: HistoryStore,
    parked: Option<ParkedStore>,
}

impl History {
    pub fn at(data_dir: &Path, computer: Computer) -> Self {
        Self {
            store: HistoryStore::in_data_dir(data_dir),
            parked: (computer == Computer::Windows).then(|| ParkedStore::windows_in(data_dir)),
        }
    }

    pub const fn demo(store: HistoryStore) -> Self {
        Self {
            store,
            parked: None,
        }
    }
}

#[tauri::command]
pub fn game_history(history: State<'_, History>) -> HistoryScreen {
    read_history(&history.store, history.parked.as_ref(), Stamp::now())
}
