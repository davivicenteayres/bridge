pub mod agents;
mod claude;
mod command;
mod computer;
pub mod demo;
pub mod elo;
mod fake;
mod history;
pub mod log;
mod preset_choices;
mod presets;
mod roles;
mod seats;
pub mod session_end;
pub mod sessions;
mod settings;
mod stamp;

pub use claude::ClaudeHost;
pub use command::{
    CommandFuture, CommandRequest, CommandResult, CommandRunner, LineSink, ProcessRunner, Secret,
};
pub use computer::Computer;
pub use fake::{Call, FakeRunner};
pub use history::{
    GameHistory, GameModeAgent, GameModeSession, HISTORY_LIMIT, HistoryAgent, HistoryError,
    HistoryStore, ParkedEntry, ReturnState,
};
pub use preset_choices::{CREATED_BY_YOU, Choice, PresetChoices, RoleChoice, role_summary};
pub use presets::{
    MCP_CONFIG_PATH, Preset, PresetEffort, PresetModel, PresetStore, PresetTools, StoreError,
    is_valid_shortcut,
};
pub use roles::AgentRole;
pub use seats::{
    ChannelSeat, ChannelSeats, ChannelsLink, LinkTarget, SEATS_ARGUMENTS, SEATS_VERSION, SeatGate,
    SeatState, SeatTask, kiwi_candidates, read_seats,
};
pub use settings::{ACCEPTS_WARNINGS, Settings, SettingsError, SettingsStore};
pub use stamp::Stamp;
