mod approval;
mod client;
mod command;
mod lines;
mod link;
#[cfg(test)]
mod link_tests;
mod pair;
#[cfg(test)]
mod tests;

pub use approval::{HEADER, signed_text};
pub use client::{
    Approval, Challenge, EloClient, EloConnection, EloError, Failure, MacHello, PING_EVERY,
    Progress, QUIET, VERSION, connect, text_to_sign,
};
pub use command::{Command, Join, NoArgs, Pair, Request, Session, Start, sha256_hex};
pub use lines::{LineError, MAX_LINE};
pub use link::{EloLink, EloLinkState, Pipe};
pub use pair::pair_code;
