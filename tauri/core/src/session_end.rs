use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;

use crate::agents::{is_attach_id, label};
use crate::command::CommandRunner;
use crate::computer::Computer;
use crate::seats::{ChannelSeats, kiwi_candidates, read_seats};
use crate::sessions::{Kind, Session, SessionError, SessionList, Sessions};

pub const SEAT_TOKEN: &str = "KIWI_SEAT_TOKEN";
const KIWI_TIMEOUT: Duration = Duration::from_secs(30);
const SEAT_LIST_TIMEOUT: Duration = Duration::from_secs(8);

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

pub struct Kiwi {
    path: Option<String>,
    runner: Arc<dyn CommandRunner>,
    timeout: Duration,
}

impl Kiwi {
    pub fn new(path: Option<String>, runner: Arc<dyn CommandRunner>) -> Self {
        Self {
            path,
            runner,
            timeout: KIWI_TIMEOUT,
        }
    }

    pub fn detect(computer: Computer, home: Option<&Path>, runner: Arc<dyn CommandRunner>) -> Self {
        let path = kiwi_candidates(computer, home)
            .into_iter()
            .find(|candidate| candidate.is_file())
            .map(|candidate| candidate.to_string_lossy().into_owned());
        Self::new(path, runner)
    }

    pub async fn listed_seats(&self) -> Option<ChannelSeats> {
        read_seats(
            self.runner.as_ref(),
            self.path.as_deref(),
            SEAT_LIST_TIMEOUT,
        )
        .await
    }

    pub async fn answers(&self) -> bool {
        crate::seats::read_seats(self.runner.as_ref(), self.path.as_deref(), self.timeout)
            .await
            .is_some()
    }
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

pub const fn action(session: &Session) -> &'static str {
    if session.is_alive() {
        "Parar"
    } else {
        "Tirar da lista"
    }
}

pub fn confirmation(session: &Session, computer: Computer) -> Confirmation {
    let here = computer.name();
    let mut lines = vec![if session.is_alive() {
        format!("O agente para no {here} e sai da lista.")
    } else {
        format!("O agente não está mais rodando no {here}. Ele sai da lista.")
    }];
    lines.push("A conversa fica guardada: dá pra voltar a ela com claude --resume.".to_owned());
    lines.push("Se ele trabalha num worktree do Claude, continua na lista, parado, pra não perder o que está lá.".to_owned());
    let verb = action(session);
    Confirmation {
        title: format!("{verb} o agente {}?", label(session)),
        action: verb.to_owned(),
        message: lines.join(" "),
    }
}

pub fn notice(outcome: &EndOutcome, session: &Session, computer: Computer) -> String {
    let name = label(session);
    match &outcome.state {
        EndState::Removed => format!("O agente {name} saiu da lista do {}.", computer.name()),
        EndState::StoppedButListed(why) => {
            format!("O agente {name} parou, mas continua na lista: {why}")
        }
        EndState::Failed(error) if session.is_alive() => {
            format!("Não parei o agente {name}: {error}")
        }
        EndState::Failed(error) => format!("Não tirei o agente {name} da lista: {error}"),
    }
}

pub async fn end(sessions: &Sessions, session: &Session) -> EndOutcome {
    let Some(id) = short_id(session).filter(|_| can_end(session)) else {
        return EndOutcome::failed(SessionError::Invalid(
            "Esse agente não tem um id que a Bridge reconheça.".to_owned(),
        ));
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
