#[cfg(windows)]
mod job;
#[cfg(windows)]
mod pipe;
mod sddl;

#[cfg(windows)]
pub use job::Job;
#[cfg(windows)]
pub use pipe::{ELO_PIPE, PipeError, create_owner_only_pipe, current_user_sid};
pub use sddl::{is_sid, owner_only_sddl};
