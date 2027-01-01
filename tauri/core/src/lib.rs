pub mod accent;
pub mod agents;
pub mod autostart;
mod claude;
mod command;
mod computer;
mod default_folder;
pub mod demo;
pub mod elo;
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
pub mod host_page;
pub mod instance;
pub mod log;
pub mod mac_view;
mod models;
mod opened_presets;
mod parked;
mod preset_choices;
mod presets;
mod project_folders;
mod roles;
mod seats;
pub mod session_end;
pub mod sessions;
mod settings;
mod stamp;
pub mod terminal;
pub mod terminal_window;
pub mod text_size;
pub mod themes;
pub mod trace;
pub mod tray_menu;
pub mod tunnel;
pub mod window;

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
    DefaultFolder, DefaultFolderView, FolderChoices, FolderChosen, NOT_THERE, OpenedFolders,
    folder_choices,
};
pub use fake::{Call, FakeRunner};
pub use game_mode::{
    DayEnd, DayEndAsk, DayEndStep, GameMode, MacSide, ModeEvent, ModeStep, ModeTarget, ModeTiming,
    NO_KIWI, RESUME_OPENING, SeatKeeper, StepState, WindowsMode, end_the_day, is_token,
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
pub use preset_choices::{
    CREATED_BY_YOU, Choice, ModelChoice, PresetChoices, RoleChoice, role_summary,
};
pub use presets::{
    MCP_CONFIG_PATH, Preset, PresetEffort, PresetModel, PresetStore, PresetTools, StoreError,
    is_valid_shortcut,
};
pub use project_folders::{NAME_TAKEN, ProjectFolders, ProjectFoldersView, ProjectKept};
pub use roles::AgentRole;
pub use seats::{
    ChannelSeat, ChannelSeats, ChannelsLink, LinkTarget, SEATS_ARGUMENTS, SEATS_VERSION, SeatGate,
    SeatState, SeatTask, find_kiwi, kiwi_candidates, read_seats,
};
pub use settings::{ACCEPTS_WARNINGS, Settings, SettingsError, SettingsStore};
pub use stamp::Stamp;
