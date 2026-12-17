mod approval;
mod approver;
mod client;
mod command;
mod lines;
mod moves;
#[cfg(test)]
mod moves_tests;
mod pair;
#[cfg(test)]
mod tests;

pub use approval::{HEADER, signed_text};
pub use approver::{ApprovalAnswer, ApprovalAsk, Approver, ApproverFuture};
pub use client::{
    Approval, Challenge, EloClient, EloConnection, EloError, Failure, MacHello, Progress, QUIET,
    VERSION, connect, text_to_sign,
};
pub use command::{Command, Join, NoArgs, Pair, Request, Session, Start, sha256_hex};
pub use lines::{LineError, MAX_LINE};
pub use moves::{
    APPROVE_WITHIN, LINK_DOWN, MacMove, MacMover, MoveOutcome, MoverFuture, NONCE_LIFE,
    NOT_SIGNABLE, run_move, run_move_within,
};
pub use pair::pair_code;
