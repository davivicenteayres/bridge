use bridge_core::log::{self, Area, Level};
use bridge_core::sheets::{SheetWord, sheet_line, wants_demo_spring};

#[tauri::command]
pub fn sheets_forced() -> bool {
    wants_demo_spring(std::env::args())
}

#[tauri::command]
pub fn sheets_say(word: SheetWord) {
    if let Some(line) = sheet_line(&word) {
        log::write(Level::Info, Area::App, &line);
    }
}
