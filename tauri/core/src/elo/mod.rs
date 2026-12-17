mod approval;
mod client;
mod command;
mod invite;
#[cfg(test)]
mod invite_tests;
mod lines;
mod link;
#[cfg(test)]
mod link_tests;
mod pair;
mod pairing;
#[cfg(test)]
mod pairing_tests;
#[cfg(test)]
mod tests;

pub use approval::{HEADER, signed_text};
pub use client::{
    Approval, Challenge, EloClient, EloConnection, EloError, Failure, MacHello, PING_EVERY,
    Progress, QUIET, VERSION, connect, text_to_sign,
};
pub use command::{Command, Join, NoArgs, Pair, Request, Session, Start, sha256_hex};
pub use invite::{InviteProblem, is_invite, is_nick, join_from_pasted};
pub use lines::{LineError, MAX_LINE};
pub use link::{EloLink, EloLinkState, Pipe};
pub use pair::pair_code;
pub use pairing::{DEMO_CODE, HelloKeys, KeyState, MAC_KEY_NAME, PairProblem, key_state, register};
