pub mod accent;
pub mod agents;
pub mod autostart;
pub mod awake;
mod claude;
mod command;
mod computer;
mod default_folder;
pub mod demo;
pub mod elo;
pub mod erasing;
mod fake;
pub mod frame;
#[cfg(test)]
#[path = "../../host/src/frozen.rs"]
mod frozen;
mod game_mode;
pub mod glass;
mod history;
mod history_screen;
mod home_road;
pub mod host_keeper;
pub mod host_logins;
pub mod host_page;
pub mod instance;
pub mod language;
pub mod log;
pub mod mac_view;
mod models;
mod opened_presets;
mod parked;
mod preset_choices;
mod presets;
mod project_folders;
mod roles;
pub mod session_end;
pub mod sessions;
mod settings;
pub mod sheets;
mod stamp;
pub mod terminal;
pub mod terminal_window;
pub mod text_size;
pub mod themes;
pub mod trace;
pub mod tray_menu;
pub mod tunnel;
pub mod use_notice;
pub mod waiting_notice;
pub mod window;
pub mod words;

pub const VERSION: &str = match option_env!("KB_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

pub use claude::{ClaudeHost, find_claude};
pub use command::{
    CommandFuture, CommandRequest, CommandResult, CommandRunner, LineSink, ProcessRunner, Secret,
};
pub use computer::Computer;
pub use default_folder::{
    DefaultFolder, DefaultFolderView, FolderChoices, FolderChosen, OpenedFolders, folder_choices,
};
pub use fake::{Call, FakeRunner};
pub use game_mode::{
    Asks, DayEnd, DayEndAgain, DayEndAsk, DayEndReach, DayEndStep, GameMode, MacPart, MacSide,
    ModeEvent, ModeStep, ModeTarget, ModeTiming, OldSeats, StepState, StillWorking, TurnsRule, Why,
    WindowsMode, end_the_day, find_kiwi, is_token, needs_a_message, resume_opening,
};
pub use history::{
    GameHistory, GameModeAgent, GameModeSession, HISTORY_LIMIT, HistoryAgent, HistoryError,
    HistoryStore, ParkedEntry, ReturnState,
};
pub use history_screen::{HistoryCard, HistoryLine, HistoryScreen, read_history};
pub use home_road::{ForgottenBy, HomeKept, HomeRoad, HomeView, Leaving};
pub use models::{ClaudeModel, ClaudeModels, ModelList};
pub use opened_presets::OpenedPresets;
pub use parked::{
    PARKED_VERSION, ParkedError, ParkedSeat, ParkedSession, ParkedSessions, ParkedStore,
};
pub use preset_choices::{Choice, ModelChoice, PresetChoices, RoleChoice, role_summary};
pub use presets::{
    MCP_CONFIG_PATH, Preset, PresetEffort, PresetModel, PresetStore, PresetTools, StoreError,
    is_valid_shortcut,
};
pub use project_folders::{ProjectFolders, ProjectFoldersView, ProjectKept};
pub use roles::AgentRole;
pub use settings::{ACCEPTS_WARNINGS, Settings, SettingsError, SettingsStore};
pub use stamp::Stamp;
