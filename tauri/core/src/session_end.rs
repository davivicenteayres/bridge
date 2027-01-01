use serde::Serialize;

use crate::agents::{is_attach_id, label};
use crate::computer::Computer;
use crate::sessions::{Kind, Session, SessionError, SessionList, Sessions};
use crate::words::agents::{end_agent, end_agent_on_windows};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EndState {
    Removed,
    StoppedButListed(String),
    Failed(SessionError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndOutcome {
    pub state: EndState,
}

impl EndOutcome {
    const fn failed(error: SessionError) -> Self {
        Self {
            state: EndState::Failed(error),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Confirmation {
    pub title: String,
    pub action: String,
    pub message: String,
}

fn short_id(session: &Session) -> Option<&str> {
    session.short_id.as_deref().filter(|id| is_attach_id(id))
}

pub fn find<'a>(list: &'a SessionList, short_id: &str) -> Option<&'a Session> {
    list.sessions
        .iter()
        .find(|session| session.short_id.as_deref() == Some(short_id))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EndNotice {
    pub text: String,
    pub problem: bool,
}

pub fn report(outcome: &EndOutcome, session: &Session, computer: Computer) -> EndNotice {
    EndNotice {
        text: notice(outcome, session, computer),
        problem: outcome.state != EndState::Removed,
    }
}

pub fn can_end(session: &Session) -> bool {
    session.kind == Kind::Background && short_id(session).is_some()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EndAction {
    Stop,
    Remove,
}

pub const fn action(session: &Session) -> EndAction {
    if session.is_alive() {
        EndAction::Stop
    } else {
        EndAction::Remove
    }
}

pub fn confirmation(session: &Session, computer: Computer) -> Confirmation {
    let here = computer.name();
    let mut lines = vec![if session.is_alive() {
        end_agent::stops(here)
    } else {
        end_agent::not_running(here)
    }];
    lines.push(end_agent::conversation_kept().to_owned());
    lines.push(end_agent::worktree_stays().to_owned());
    let name = label(session);
    let (title, verb) = match action(session) {
        EndAction::Stop => (end_agent::asks_stop(&name), end_agent::stop()),
        EndAction::Remove => (end_agent::asks_remove(&name), end_agent::remove()),
    };
    Confirmation {
        title,
        action: verb.to_owned(),
        message: lines.join(" "),
    }
}

pub fn notice(outcome: &EndOutcome, session: &Session, computer: Computer) -> String {
    let name = label(session);
    match &outcome.state {
        EndState::Removed => end_agent::left(&name, computer.name()),
        EndState::StoppedButListed(why) => end_agent::stopped_but_listed(&name, why),
        EndState::Failed(error) if session.is_alive() => {
            end_agent::not_stopped(&name, &error.to_string())
        }
        EndState::Failed(error) => end_agent_on_windows::not_removed(&name, &error.to_string()),
    }
}

pub async fn end(sessions: &Sessions, session: &Session) -> EndOutcome {
    let Some(id) = short_id(session).filter(|_| can_end(session)) else {
        return EndOutcome::failed(SessionError::Invalid(end_agent::no_known_id().to_owned()));
    };
    let alive = session.is_alive();
    if alive && let Err(error) = sessions.stop(id).await {
        return EndOutcome::failed(error);
    }
    let state = match sessions.remove(id).await {
        Ok(()) => EndState::Removed,
        Err(error) if alive => EndState::StoppedButListed(error.to_string()),
        Err(error) => EndState::Failed(error),
    };
    EndOutcome { state }
}

#[cfg(test)]
mod tests;
