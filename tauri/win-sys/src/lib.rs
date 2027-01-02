#[cfg(windows)]
mod accent;
#[cfg(windows)]
mod awake;
#[cfg(windows)]
pub mod children;
#[cfg(windows)]
mod chip;
#[cfg(windows)]
pub mod desktop;
pub mod disk;
#[cfg(windows)]
mod elevated;
#[cfg(windows)]
mod file;
#[cfg(windows)]
mod hello;
#[cfg(windows)]
mod instance;
#[cfg(windows)]
mod job;
#[cfg(windows)]
mod languages;
#[cfg(windows)]
mod message;
#[cfg(windows)]
mod notice;
#[cfg(windows)]
mod page;
#[cfg(windows)]
mod pipe;
#[cfg(windows)]
mod presence;
#[cfg(windows)]
mod registry;
mod sddl;
#[cfg(windows)]
mod snap;
mod snap_place;
#[cfg(windows)]
mod stdio;
#[cfg(windows)]
mod system_menu;

#[cfg(windows)]
pub use accent::{AccentRead, accent_tones};
#[cfg(windows)]
pub use awake::{PowerSource, StaysAwake, power_source};
#[cfg(windows)]
pub use children::wait_for_children;
#[cfg(windows)]
pub use chip::{ChipError, ChipKey, ORDER_KEYS};
#[cfg(windows)]
pub use desktop::{
    DesktopProcess, DesktopWindow, bring_to_front, console_window_of, process_started, processes,
    top_windows,
};
#[cfg(windows)]
pub use elevated::is_elevated;
#[cfg(windows)]
pub use file::restrict_file_to_owner;
#[cfg(windows)]
pub use hello::{
    BridgeName, HELLO_KEY, HelloError, confirm, confirm_public_key, create_confirm_key, create_key,
    delete_confirm_key, delete_key, hello_supported, public_key, sign,
};
#[cfg(windows)]
pub use instance::{
    Answer, BRIDGE_INSTANCE, Called, ClosingSignal, FirstInstance, Instance, SecondInstance,
    claim_instance,
};
#[cfg(windows)]
pub use job::Job;
#[cfg(windows)]
pub use languages::preferred_languages;
#[cfg(windows)]
pub use message::{says_yes, show_message};
#[cfg(windows)]
pub use notice::Notices;
#[cfg(windows)]
pub use page::{open_notice_settings, open_page};
#[cfg(windows)]
pub use pipe::{
    ELO_INSTANCES, ELO_PIPE, PipeError, add_owner_only_instance, create_owner_only_pipe,
    current_user_sid,
};
#[cfg(windows)]
pub use presence::{Presence, confirm_presence, presence_is_missing};
#[cfg(windows)]
pub use registry::{Hive, read_dword, read_text};
pub use sddl::{is_sid, owner_only_sddl};
#[cfg(windows)]
pub use snap::{SnapEvent, SnapOverlay, attach_snap_overlay};
pub use snap_place::{ButtonPlace, MAXIMIZE_BUTTON, Spot, place_button};
#[cfg(windows)]
pub use stdio::keep_stdio_from_children;
#[cfg(windows)]
pub use system_menu::open_system_menu;
