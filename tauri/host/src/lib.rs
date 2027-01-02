#[cfg(all(feature = "keys-from-the-bridge", not(debug_assertions)))]
compile_error!("keys from the bridge are only for the proof and never ship");

pub mod about_you;
pub mod account;
#[cfg(unix)]
pub mod allowing;
pub mod called;
#[cfg(unix)]
pub mod checking;
#[cfg(all(windows, not(feature = "keys-from-the-bridge")))]
pub mod chip;
#[cfg(unix)]
pub mod claude_path;
pub mod client;
pub mod code;
pub mod computers;
pub mod confirm;
pub mod crossing;
pub mod desk;
pub mod disk;
#[cfg(unix)]
pub mod door;
pub mod erasing;
pub mod errands;
pub mod forgetting;
#[cfg(unix)]
pub mod free_sudo;
#[cfg(test)]
mod frozen;
pub mod hands;
#[cfg(unix)]
pub mod in_the_way;
pub mod inside;
#[cfg(unix)]
pub mod installing;
pub mod join;
pub mod joining;
pub mod joins;
pub mod kept;
pub mod keyring;
pub mod last_seen_at;
pub mod launch;
pub mod letter;
pub mod link;
pub mod login;
pub mod logins;
pub mod marks;
pub mod members;
pub mod names;
pub mod net;
pub mod order;
pub mod peers;
pub mod photo;
pub mod post;
pub mod process;
pub mod program;
#[cfg(any(test, feature = "keys-from-the-bridge"))]
mod proof_folder;
#[cfg(unix)]
pub mod readiness;
pub mod roads;
pub mod roster;
#[cfg(unix)]
pub mod service;
pub mod signing;
pub mod starting_again;
pub mod stirs;
#[cfg(unix)]
pub mod terminal;
pub mod told_names;
pub mod touch;
pub mod trust;
#[cfg(unix)]
pub mod updating;
pub mod uses;
pub mod visits;
pub mod vouching;
