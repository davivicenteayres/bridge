pub mod agents;
mod claude;
mod command;
mod computer;
pub mod demo;
mod fake;
mod roles;
mod seats;
pub mod session_end;
pub mod sessions;

pub use claude::ClaudeHost;
pub use command::{
    CommandFuture, CommandRequest, CommandResult, CommandRunner, LineSink, ProcessRunner, Secret,
};
pub use computer::Computer;
pub use fake::{Call, FakeRunner};
pub use roles::AgentRole;
pub use seats::{
    ChannelSeat, ChannelSeats, ChannelsLink, LinkTarget, SEATS_ARGUMENTS, SEATS_VERSION, SeatGate,
    SeatState, SeatTask, kiwi_candidates, read_seats,
};
