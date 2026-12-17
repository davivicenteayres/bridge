pub mod agents;
mod claude;
mod command;
mod computer;
pub mod elo;
mod fake;
pub mod log;
mod preset_choices;
mod presets;
mod roles;
mod seats;
pub mod sessions;

pub use claude::ClaudeHost;
pub use command::{
    CommandFuture, CommandRequest, CommandResult, CommandRunner, LineSink, ProcessRunner,
};
pub use computer::Computer;
pub use fake::{Call, FakeRunner};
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
