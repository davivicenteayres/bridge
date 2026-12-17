use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use serde_json::value::RawValue;
use tokio::time::Instant;

use super::approver::{ApprovalAnswer, ApprovalAsk, Approver};
use super::client::{Challenge, EloClient, EloError, Progress, text_to_sign};
use super::command::{Command, NoArgs, Session};

pub const NONCE_LIFE: Duration = Duration::from_secs(120);
pub const APPROVE_WITHIN: Duration = Duration::from_secs(110);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacMove {
    ToWindows { session: String },
    ToMac { session: String },
    Stop { session: String },
    Park,
    Resume,
}

impl MacMove {
    pub fn command(&self) -> Command {
        let session = |id: &String| Session {
            session: id.clone(),
        };
        match self {
            Self::ToWindows { session: id } => Command::CrossingToWindows(session(id)),
            Self::ToMac { session: id } => Command::CrossingToMac(session(id)),
            Self::Stop { session: id } => Command::SessionStop(session(id)),
            Self::Park => Command::MacPark(NoArgs {}),
            Self::Resume => Command::MacResume(NoArgs {}),
        }
    }

    pub fn offered(&self, announced: &[String]) -> bool {
        let action = self.command().action();
        announced.iter().any(|served| served == action)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveOutcome {
    Done(String),
    NotOffered,
    Refused,
    Expired,
    Failed(String),
}

pub type MoverFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, EloError>> + Send + 'a>>;

pub trait MacMover: Send + Sync {
    fn announced(&self) -> Vec<String>;
    fn challenge<'a>(&'a self, command: &'a Command) -> MoverFuture<'a, Challenge>;
    fn approved<'a>(
        &'a self,
        command: &'a Command,
        key: &'a str,
        nonce: &'a str,
        signature: &'a [u8],
        on_event: &'a mut (dyn FnMut(Progress) + Send),
    ) -> MoverFuture<'a, Box<RawValue>>;
}

impl MacMover for EloClient {
    fn announced(&self) -> Vec<String> {
        self.mac().actions.clone()
    }

    fn challenge<'a>(&'a self, command: &'a Command) -> MoverFuture<'a, Challenge> {
        Box::pin(EloClient::challenge(self, command))
    }

    fn approved<'a>(
        &'a self,
        command: &'a Command,
        key: &'a str,
        nonce: &'a str,
        signature: &'a [u8],
        on_event: &'a mut (dyn FnMut(Progress) + Send),
    ) -> MoverFuture<'a, Box<RawValue>> {
        Box::pin(EloClient::approved(
            self, command, key, nonce, signature, on_event,
        ))
    }
}

pub const LINK_DOWN: &str = "O elo com o Mac caiu.";
pub const NO_ANSWER: &str = "O Mac não respondeu a tempo.";
pub const UNKNOWN_ANSWER: &str = "O Mac respondeu num formato que esta Bridge não conhece.";
pub const NOT_SIGNABLE: &str = "O Mac mandou uma aprovação que esta Bridge não sabe assinar.";

fn words(error: EloError) -> String {
    match error {
        EloError::Refused(failure) => failure.message,
        EloError::Closed | EloError::Silent | EloError::Bye(_) | EloError::Io(_) => {
            LINK_DOWN.to_owned()
        }
        EloError::TimedOut => NO_ANSWER.to_owned(),
        EloError::NotSignable => NOT_SIGNABLE.to_owned(),
        EloError::TooLong | EloError::BadLine | EloError::OtherVersion | EloError::BadResult => {
            UNKNOWN_ANSWER.to_owned()
        }
    }
}

pub async fn run_move(
    mover: &dyn MacMover,
    approver: &dyn Approver,
    what: String,
    kind: &MacMove,
    on_event: impl FnMut(Progress) + Send,
) -> MoveOutcome {
    run_move_within(mover, approver, what, kind, APPROVE_WITHIN, on_event).await
}

pub async fn run_move_within(
    mover: &dyn MacMover,
    approver: &dyn Approver,
    what: String,
    kind: &MacMove,
    within: Duration,
    mut on_event: impl FnMut(Progress) + Send,
) -> MoveOutcome {
    if !kind.offered(&mover.announced()) {
        return MoveOutcome::NotOffered;
    }
    let command = kind.command();
    let challenge = match mover.challenge(&command).await {
        Ok(challenge) => challenge,
        Err(error) => return MoveOutcome::Failed(words(error)),
    };
    let deadline = Instant::now() + within;
    let text = match text_to_sign(&command, &challenge) {
        Ok(text) => text,
        Err(error) => return MoveOutcome::Failed(words(error)),
    };
    let ask = ApprovalAsk {
        action: command.action(),
        what,
        summary: challenge.summary.clone(),
        text,
        deadline,
    };
    let Ok(answer) = tokio::time::timeout_at(deadline, approver.approve(ask)).await else {
        return MoveOutcome::Expired;
    };
    let (key, signature) = match answer {
        ApprovalAnswer::Signed { key, signature } => (key, signature),
        ApprovalAnswer::Refused => return MoveOutcome::Refused,
        ApprovalAnswer::Failed(why) => return MoveOutcome::Failed(why),
    };
    if Instant::now() >= deadline {
        return MoveOutcome::Expired;
    }
    match mover
        .approved(&command, &key, &challenge.nonce, &signature, &mut on_event)
        .await
    {
        Ok(answer) => MoveOutcome::Done(answer.get().to_owned()),
        Err(error) => MoveOutcome::Failed(words(error)),
    }
}
