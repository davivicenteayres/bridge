pub mod agents;
mod claude;
mod command;
mod computer;
pub mod elo;
mod fake;
mod history;
mod parked;
mod roles;
mod seats;
pub mod sessions;
mod stamp;

pub use claude::ClaudeHost;
pub use command::{
    CommandFuture, CommandRequest, CommandResult, CommandRunner, LineSink, ProcessRunner,
};
pub use computer::Computer;
pub use fake::{Call, FakeRunner};
pub use history::{
    GameHistory, GameModeAgent, GameModeSession, HISTORY_LIMIT, HistoryAgent, HistoryError,
    HistoryStore, ParkedEntry, ReturnState,
};
pub use parked::{
    PARKED_VERSION, ParkedError, ParkedSeat, ParkedSession, ParkedSessions, ParkedStore,
};
pub use roles::AgentRole;
pub use seats::{
    ChannelSeat, ChannelSeats, ChannelsLink, LinkTarget, SEATS_ARGUMENTS, SEATS_VERSION, SeatGate,
    SeatState, SeatTask, kiwi_candidates, read_seats,
};
pub use stamp::Stamp;
