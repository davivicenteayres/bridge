use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;

use crate::agents::{is_attach_id, label};
use crate::command::{CommandRequest, CommandResult, CommandRunner, Secret};
use crate::computer::Computer;
use crate::seats::{ChannelSeat, ChannelSeats, SEATS_ARGUMENTS, kiwi_candidates, read_seats};
use crate::sessions::checks;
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
    pub freed_seat: Option<String>,
    pub seat_problem: Option<String>,
}

impl EndOutcome {
    const fn failed(error: SessionError) -> Self {
        Self {
            state: EndState::Failed(error),
            freed_seat: None,
            seat_problem: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Confirmation {
    pub title: String,
    pub action: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldSeat {
    pub channel: String,
    pub handle: String,
    token: Secret,
}

impl HeldSeat {
    pub fn kept(channel: String, handle: String, token: String) -> Self {
        Self {
            channel,
            handle,
            token: Secret::new(token),
        }
    }

    pub const fn token(&self) -> &Secret {
        &self.token
    }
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

    async fn run(
        &self,
        path: &str,
        arguments: Vec<String>,
        folder: Option<&str>,
        token: Option<&Secret>,
    ) -> CommandResult {
        let mut request = CommandRequest::new(path, arguments, self.timeout);
        if let Some(folder) = folder {
            request = request.in_folder(folder);
        }
        if let Some(token) = token {
            request = request.with_env(SEAT_TOKEN, token.clone());
        }
        self.runner.run(request).await
    }

    pub async fn answers(&self) -> bool {
        crate::seats::read_seats(self.runner.as_ref(), self.path.as_deref(), self.timeout)
            .await
            .is_some()
    }

    async fn seats(&self) -> Result<Option<ChannelSeats>, SessionError> {
        let Some(path) = self.path.as_deref() else {
            return Ok(None);
        };
        let arguments = SEATS_ARGUMENTS
            .iter()
            .map(|word| (*word).to_owned())
            .collect();
        let result = self.run(path, arguments, None, None).await;
        if let Some(error) = kiwi_error(&result, "A lista de assentos") {
            return Err(error);
        }
        ChannelSeats::parse(&result).map(Some).ok_or_else(|| {
            SessionError::Failed("O kiwi respondeu num formato que não conheço.".to_owned())
        })
    }

    pub async fn hold(&self, seat: &ChannelSeat, folder: &str) -> Result<HeldSeat, SessionError> {
        let path = self
            .path
            .as_deref()
            .ok_or_else(|| SessionError::Failed("Não achei o kiwi nesse computador.".to_owned()))?;
        if let Some(problem) = seat_problem(&seat.channel, &seat.handle) {
            return Err(SessionError::Invalid(problem));
        }
        let arguments = seat_arguments(&seat.channel, &seat.handle, &["seat", "hold"]);
        let result = self.run(path, arguments, Some(folder), None).await;
        if let Some(error) = kiwi_error(&result, &format!("Segurar o assento de @{}", seat.handle))
        {
            return Err(error);
        }
        let token = result
            .stdout
            .lines()
            .map(str::trim)
            .rfind(|line| !line.is_empty())
            .unwrap_or_default();
        if !is_token(token) || token.len() < 20 {
            return Err(SessionError::Failed(format!(
                "O kiwi não devolveu o token do assento de @{}.",
                seat.handle
            )));
        }
        Ok(HeldSeat {
            channel: seat.channel.clone(),
            handle: seat.handle.clone(),
            token: Secret::new(token),
        })
    }

    pub async fn bind(
        &self,
        held: &HeldSeat,
        session_id: &str,
        folder: &str,
    ) -> Option<SessionError> {
        let Some(path) = self.path.as_deref() else {
            return Some(SessionError::Failed(
                "Não achei o kiwi nesse computador.".to_owned(),
            ));
        };
        if !checks::is_valid_session_id(session_id) {
            return Some(SessionError::Invalid(format!(
                "Agente inválido: {session_id}"
            )));
        }
        let arguments = seat_arguments(
            &held.channel,
            &held.handle,
            &[
                "seat",
                "bind",
                "--harness",
                "claude",
                "--session",
                session_id,
            ],
        );
        let result = self
            .run(path, arguments, Some(folder), Some(&held.token))
            .await;
        kiwi_error(&result, &format!("Devolver o assento de @{}", held.handle))
    }

    pub async fn release(&self, held: &HeldSeat, folder: &str) -> Option<SessionError> {
        let Some(path) = self.path.as_deref() else {
            return Some(SessionError::Failed(
                "Não achei o kiwi nesse computador.".to_owned(),
            ));
        };
        let arguments = seat_arguments(&held.channel, &held.handle, &["seat", "release"]);
        let result = self
            .run(path, arguments, Some(folder), Some(&held.token))
            .await;
        kiwi_error(&result, &format!("Soltar o assento de @{}", held.handle))
    }
}

pub fn is_spent(problem: &SessionError) -> bool {
    let SessionError::Failed(why) = problem else {
        return false;
    };
    why.contains("isn't held") || why.contains("is held with another KIWI_SEAT_TOKEN")
}

fn seat_arguments(channel: &str, handle: &str, rest: &[&str]) -> Vec<String> {
    ["-c", channel, "--as", handle]
        .iter()
        .chain(rest)
        .map(|word| (*word).to_owned())
        .collect()
}

fn seat_problem(channel: &str, handle: &str) -> Option<String> {
    (!checks::is_valid_short_id(channel) || !checks::is_valid_short_id(handle))
        .then(|| format!("Assento inválido: {channel} @{handle}"))
}

fn is_token(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 200
        && !text.starts_with('-')
        && text
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "_-".contains(character))
}

fn kiwi_error(result: &CommandResult, what: &str) -> Option<SessionError> {
    if result.timed_out {
        return Some(SessionError::TimedOut(what.to_owned()));
    }
    if result.exit_code == 0 {
        return None;
    }
    let mut why = format!("{what} saiu com erro {}", result.exit_code);
    if let Some(detail) =
        checks::first_line(&result.stderr).or_else(|| checks::first_line(&result.stdout))
    {
        why.push_str(": ");
        why.push_str(detail);
    }
    Some(SessionError::Failed(why))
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
        problem: outcome.state != EndState::Removed || outcome.seat_problem.is_some(),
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

pub fn confirmation(
    session: &Session,
    computer: Computer,
    seat: Option<&ChannelSeat>,
) -> Confirmation {
    let here = computer.name();
    let mut lines = vec![if session.is_alive() {
        format!("O agente para no {here} e sai da lista.")
    } else {
        format!("O agente não está mais rodando no {here}. Ele sai da lista.")
    }];
    lines.push("A conversa fica guardada: dá pra voltar a ela com claude --resume.".to_owned());
    lines.push("Se ele abriu um worktree e não há nada sem push, o worktree sai junto.".to_owned());
    if let Some(seat) = seat {
        lines.push(format!(
            "O assento de @{} no canal {} fica livre, e o canal não acorda o agente.",
            seat.handle, seat.channel
        ));
    }
    let verb = action(session);
    Confirmation {
        title: format!("{verb} o agente {}?", label(session)),
        action: verb.to_owned(),
        message: lines.join(" "),
    }
}

pub fn release_command(channel: &str, handle: &str, computer: Computer) -> String {
    let kiwi = match computer {
        Computer::Mac => "kiwi",
        Computer::Windows => r#"& "$env:USERPROFILE\.kiwi\bin\kiwi.exe""#,
    };
    format!("{kiwi} -c {channel} --as {handle} seat release --stale --force")
}

fn stuck_seat(held: &HeldSeat, computer: Computer, why: &SessionError) -> String {
    let place = match computer {
        Computer::Mac => "no terminal do Mac",
        Computer::Windows => "no PowerShell do Windows",
    };
    format!(
        "O assento de @{} ficou segurado, sem agente ({why}). Pra soltar, rode {place}: {}",
        held.handle,
        release_command(&held.channel, &held.handle, computer)
    )
}

pub fn notice(outcome: &EndOutcome, session: &Session, computer: Computer) -> String {
    let name = label(session);
    let mut text = match &outcome.state {
        EndState::Removed => format!("O agente {name} saiu da lista do {}.", computer.name()),
        EndState::StoppedButListed(why) => {
            format!("O agente {name} parou, mas continua na lista: {why}")
        }
        EndState::Failed(error) if session.is_alive() => {
            format!("Não parei o agente {name}: {error}")
        }
        EndState::Failed(error) => format!("Não tirei o agente {name} da lista: {error}"),
    };
    if let Some(handle) = &outcome.freed_seat {
        text.push_str(&format!(" O assento de @{handle} ficou livre."));
    }
    if let Some(problem) = &outcome.seat_problem {
        text.push(' ');
        text.push_str(problem);
    }
    text
}

pub async fn seat_of(kiwi: &Kiwi, session: &Session) -> Result<Option<ChannelSeat>, SessionError> {
    Ok(kiwi
        .seats()
        .await?
        .and_then(|seats| seats.seat_of_session(session).cloned()))
}

pub async fn end(sessions: &Sessions, kiwi: &Kiwi, session: &Session) -> EndOutcome {
    let Some(id) = short_id(session).filter(|_| can_end(session)) else {
        return EndOutcome::failed(SessionError::Invalid(
            "Esse agente não tem um id que a Bridge reconheça.".to_owned(),
        ));
    };
    let alive = session.is_alive();
    let held = match hold_seat(kiwi, session, alive).await {
        Ok(held) => held,
        Err(error) => return EndOutcome::failed(error),
    };
    if alive && let Err(error) = sessions.stop(id).await {
        give_back(kiwi, held.as_ref(), session).await;
        return EndOutcome::failed(error);
    }
    let mut outcome = EndOutcome {
        state: EndState::Removed,
        freed_seat: None,
        seat_problem: None,
    };
    if let Err(error) = sessions.remove(id).await {
        if !alive {
            give_back(kiwi, held.as_ref(), session).await;
            return EndOutcome::failed(error);
        }
        outcome.state = EndState::StoppedButListed(error.to_string());
    }
    if let Some(held) = held {
        match kiwi.release(&held, &session.cwd).await {
            Some(error) => {
                outcome.seat_problem = Some(stuck_seat(&held, sessions.computer(), &error));
            }
            None => outcome.freed_seat = Some(held.handle),
        }
    }
    outcome
}

async fn hold_seat(
    kiwi: &Kiwi,
    session: &Session,
    alive: bool,
) -> Result<Option<HeldSeat>, SessionError> {
    let untouched = if alive {
        "O agente não parou"
    } else {
        "O agente continua na lista"
    };
    let seat = seat_of(kiwi, session).await.map_err(|error| {
        SessionError::Failed(format!(
            "Não li os assentos do canal ({error}). {untouched}, pra o canal não acordá-lo depois."
        ))
    })?;
    let Some(seat) = seat else {
        return Ok(None);
    };
    kiwi.hold(&seat, &session.cwd)
        .await
        .map(Some)
        .map_err(|error| {
            SessionError::Failed(format!(
                "Não consegui segurar o assento de @{} ({error}). {untouched}.",
                seat.handle
            ))
        })
}

async fn give_back(kiwi: &Kiwi, held: Option<&HeldSeat>, session: &Session) {
    let (Some(held), Some(session_id)) = (held, session.session_id.as_deref()) else {
        return;
    };
    kiwi.bind(held, session_id, &session.cwd).await;
}

#[cfg(test)]
mod tests;
