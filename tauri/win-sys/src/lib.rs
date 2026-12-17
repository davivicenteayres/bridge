#[cfg(windows)]
mod hello;
#[cfg(windows)]
mod pipe;
mod sddl;

#[cfg(windows)]
pub use hello::{HELLO_KEY, HelloError, create_key, delete_key, hello_supported, public_key, sign};
#[cfg(windows)]
pub use pipe::{ELO_PIPE, PipeError, create_owner_only_pipe, current_user_sid};
pub use sddl::{is_sid, owner_only_sddl};
