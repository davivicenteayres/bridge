mod approval;
mod approvals;
#[cfg(test)]
mod approvals_tests;
mod approver;
mod client;
mod command;
mod lines;
mod link;
#[cfg(test)]
mod link_tests;
mod message;
mod moves;
#[cfg(test)]
mod moves_tests;
mod pair;
mod pairing;
#[cfg(test)]
mod pairing_tests;
mod say;
mod start;
#[cfg(test)]
mod start_tests;
#[cfg(test)]
mod tests;

pub use approval::{HEADER, TRUST_LINE, TRUST_WORDS, confirms, is_hidden, signed_text};
pub use approvals::{
    ApprovalCard, ApprovalChanges, Approvals, BUSY, BUSY_LINE, CANCELED, DemoHello, EXPIRED,
    EXPIRED_LINE, HELLO_CANCELED_LINE, HELLO_FAILED_LINE, HELLO_SIGNED_LINE, HELLO_STOPPED_LINE,
    REFUSED, REFUSED_LINE, STOPPED, SignFailure, Signer, asked_line, demo_ask, demo_message_ask,
    demo_start_ask,
};
pub use approver::{ApprovalAnswer, ApprovalAsk, Approver, ApproverFuture};
pub use client::{
    Approval, Challenge, EloClient, EloConnection, EloError, Failure, HELLO_WAIT, LIFE_WAIT,
    MacHello, PING_EVERY, Progress, QUIET, REPLACED, Replace, VERSION, connect, connect_within,
    text_to_sign,
};
pub use command::{
    Command, NoArgs, OfComputer, Pair, Request, Said, Session, Sessions, Start, sha256_hex,
};
pub use lines::{LineError, MAX_LINE};
pub use link::{EloLink, EloLinkState, Pipe};
pub use message::{MAX_MESSAGE, Message, message_problem};
pub use moves::{
    APPROVE_WITHIN, Asked, BATCH_ACTION, DemoMover, LATE_LINE, LINK_DOWN, MAX_BATCH, MOVING,
    MacMove, MacMover, MoveGate, MoveKind, MoveOutcome, MoveResult, MoveStep, MoveTurn,
    MoverFuture, NONCE_LIFE, NOT_SIGNABLE, OLD_MAC, agents_in, batch_outcomes, batch_title,
    numbered, result_line, run_move, run_move_within, run_moves,
};
pub use pair::{key_digest, pair_code};
pub use pairing::{
    DEMO_CODE, HelloKeys, KeyState, MAC_KEY_NAME, PairProblem, key_state, register, remove_key,
};
pub use say::{NO_MESSAGES, outcome_of, plan_message};
pub use start::{StartAnswer, StartAsked, answer_of, plan_start};
