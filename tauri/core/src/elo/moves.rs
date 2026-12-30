use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use tokio::time::Instant;

use super::approval::confirms;
use super::approvals::EXPIRED_LINE;
use super::approver::{ApprovalAnswer, ApprovalAsk, Approver};
use super::client::{Challenge, EloClient, EloError, Progress, text_to_sign};
use super::command::{Command, NoArgs, Park, Request, Said, Session, Sessions, Start};
use super::message::Message;
use crate::demo::DemoAnswered;
use crate::log::Level;

pub const NONCE_LIFE: Duration = Duration::from_secs(120);
pub const BATCH_ACTION: &str = "crossing.toWindowsBatch";
pub const MAX_BATCH: usize = 16;
pub const APPROVE_WITHIN: Duration = Duration::from_secs(110);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacMove {
    ToWindows { session: String },
    ToMac { session: String },
    Stop { session: String },
    Message(Said),
    Park,
    ParkNow,
    Resume,
    Approve { request: String },
    Deny { request: String },
    Start(Start),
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
            Self::Message(said) => Command::SessionMessage(said.clone()),
            Self::Park => Command::MacPark(Park { now: None }),
            Self::ParkNow => Command::MacPark(Park { now: Some(true) }),
            Self::Resume => Command::MacResume(NoArgs {}),
            Self::Approve { request } => Command::BuildApprove(Request {
                request: request.clone(),
            }),
            Self::Deny { request } => Command::BuildDeny(Request {
                request: request.clone(),
            }),
            Self::Start(start) => Command::SessionStart(start.clone()),
        }
    }

    pub fn offered(&self, announced: &[String]) -> bool {
        let action = self.command().action();
        announced.iter().any(|served| served == action)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MoveKind {
    ToWindows,
    ToMac,
    Stop,
    Park,
    ParkNow,
    Resume,
    ApproveBuild,
    DenyBuild,
}

pub fn is_request_id(text: &str) -> bool {
    (1..=64).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

impl MacMove {
    pub fn asked(kind: MoveKind, session: Option<&str>) -> Option<Self> {
        let id = || {
            session
                .filter(|id| crate::log::is_session_id(id))
                .map(str::to_owned)
        };
        let request = || session.filter(|id| is_request_id(id)).map(str::to_owned);
        let alone = session.is_none();
        match kind {
            MoveKind::ToWindows => id().map(|session| Self::ToWindows { session }),
            MoveKind::ToMac => id().map(|session| Self::ToMac { session }),
            MoveKind::Stop => id().map(|session| Self::Stop { session }),
            MoveKind::Park => alone.then_some(Self::Park),
            MoveKind::ParkNow => alone.then_some(Self::ParkNow),
            MoveKind::Resume => alone.then_some(Self::Resume),
            MoveKind::ApproveBuild => request().map(|request| Self::Approve { request }),
            MoveKind::DenyBuild => request().map(|request| Self::Deny { request }),
        }
    }

    pub fn what(&self, name: Option<&str>) -> String {
        let who = name.unwrap_or("o agente");
        match self {
            Self::ToWindows { .. } => format!("Trazer {who} pra cá"),
            Self::ToMac { .. } => format!("Mandar {who} pro Mac"),
            Self::Stop { .. } => format!("Parar {who} no Mac"),
            Self::Message(_) => format!("Enviar uma mensagem pra {who} no Mac"),
            Self::Park => "Desligar tudo no Mac".to_owned(),
            Self::ParkNow => "Desligar tudo no Mac agora, sem esperar".to_owned(),
            Self::Resume => "Religar o Mac".to_owned(),
            Self::Approve { .. } => format!("Aprovar o build de {}", name.unwrap_or("um repo")),
            Self::Deny { .. } => format!("Negar o build de {}", name.unwrap_or("um repo")),
            Self::Start(start) => match name {
                Some(preset) => format!("Abrir um agente {preset} {}", place_of(start)),
                None => format!("Abrir um agente {}", place_of(start)),
            },
        }
    }
}

fn place_of(start: &Start) -> String {
    start.project.as_ref().map_or_else(
        || "na pasta padrão do Mac".to_owned(),
        |project| format!("em {project} no Mac"),
    )
}

#[derive(Debug, Default)]
pub struct MoveGate(std::sync::atomic::AtomicBool);

pub struct MoveTurn<'a>(&'a MoveGate);

impl MoveGate {
    pub fn try_start(&self) -> Option<MoveTurn<'_>> {
        self.0
            .compare_exchange(
                false,
                true,
                std::sync::atomic::Ordering::SeqCst,
                std::sync::atomic::Ordering::SeqCst,
            )
            .ok()
            .map(|_| MoveTurn(self))
    }

    pub fn busy(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl Drop for MoveTurn<'_> {
    fn drop(&mut self) {
        self.0.0.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

pub const MOVING: &str = "Já tem uma ação no Mac em andamento. Espere ela terminar.";

#[derive(Default)]
pub struct DemoMover {
    pub answered: DemoAnswered,
}

impl MacMover for DemoMover {
    fn announced(&self) -> Vec<String> {
        [
            "mac.status",
            "mac.sessions",
            "mac.seats",
            "crossing.toWindows",
            "crossing.toMac",
            BATCH_ACTION,
            "session.stop",
            "session.message",
            "mac.park",
            "mac.resume",
            "build.pending",
            "build.approve",
            "build.deny",
            "mac.presets",
            "session.start",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn challenge<'a>(&'a self, command: &'a Command) -> MoverFuture<'a, Challenge> {
        let summary = match command {
            Command::CrossingToWindows(_) => "O agente sai do Mac e abre no Windows.",
            Command::CrossingToWindowsBatch(_) => "Os agentes saem do Mac e abrem no Windows.",
            Command::CrossingToMac(_) => "O agente sai do Windows e abre no Mac.",
            Command::SessionStop(_) => "O agente para no Mac.",
            Command::SessionMessage(_) => "O agente do Mac recebe a mensagem.",
            Command::MacPark(Park { now: Some(true) }) => {
                "Os agentes do Mac param já, sem esperar um ponto seguro, e ficam guardados pra religar."
            }
            Command::MacPark(_) => "Os agentes do Mac param e ficam guardados pra religar.",
            Command::BuildApprove(_) => "O Mac roda o build, e o resultado sai no canal.",
            Command::BuildDeny(_) => "O Mac não roda o build, e o canal fica sabendo.",
            Command::SessionStart(_) => "Um agente novo abre em segundo plano no Mac.",
            _ => "Os agentes guardados voltam a rodar no Mac.",
        };
        Box::pin(std::future::ready(Ok(Challenge {
            nonce: "A".repeat(43),
            summary: vec![
                summary.to_owned(),
                "Demonstração: nada muda no Mac.".to_owned(),
            ],
            signed: Vec::new(),
            message: message_of(command).cloned(),
        })))
    }

    fn approved<'a>(
        &'a self,
        command: &'a Command,
        _key: &'a str,
        _nonce: &'a str,
        _signature: &'a [u8],
        on_event: &'a mut (dyn FnMut(Progress) + Send),
    ) -> MoverFuture<'a, Box<RawValue>> {
        if matches!(command, Command::BuildApprove(_) | Command::BuildDeny(_)) {
            self.answered.answer();
        }
        let sessions = match command {
            Command::CrossingToWindowsBatch(batch) => batch.sessions.as_slice(),
            _ => &[],
        };
        let agents = u32::try_from(sessions.len()).ok().filter(|n| *n > 0);
        for agent in 1..=agents.unwrap_or(1) {
            for (done, step) in ["conferindo", "mudando", "pronto"].iter().enumerate() {
                on_event(Progress {
                    step: (*step).to_owned(),
                    done: u32::try_from(done).unwrap_or(0) + 1,
                    of: 3,
                    agent: agents.map(|_| agent),
                    agents,
                });
            }
        }
        let answer = if matches!(command, Command::SessionMessage(_)) {
            Ok(r#"{"delivery":"delivered"}"#.to_owned())
        } else if sessions.is_empty() {
            Ok("{}".to_owned())
        } else {
            serde_json::to_string(&DemoBatch {
                agents: sessions
                    .iter()
                    .map(|session| DemoCrossed {
                        session,
                        outcome: "crossed",
                    })
                    .collect(),
            })
            .map_err(|_| EloError::BadResult)
        };
        Box::pin(std::future::ready(answer.and_then(|json| {
            RawValue::from_string(json).map_err(|_| EloError::BadResult)
        })))
    }
}

#[derive(Serialize)]
struct DemoCrossed<'a> {
    session: &'a str,
    outcome: &'static str,
}

#[derive(Serialize)]
struct DemoBatch<'a> {
    agents: Vec<DemoCrossed<'a>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveOutcome {
    Done(String),
    NotOffered,
    Refused,
    Expired,
    Failed(String),
    Unanswered(String),
    NotTried,
    Unread,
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

pub const OLD_MAC: &str =
    "A Bridge do Mac está desatualizada. Atualize lá pra abrir um agente daqui.";
const OLD_BAD_ARGS: &str = "Os dados do pedido não têm a forma dessa ação.";

const fn message_of(command: &Command) -> Option<&Message> {
    match command {
        Command::SessionStart(start) => start.message.as_ref(),
        Command::SessionMessage(said) => Some(&said.message),
        _ => None,
    }
}

fn challenge_words(command: &Command, error: EloError) -> String {
    match (command, &error) {
        (Command::SessionStart(_), EloError::Refused(failure))
            if failure.code == "bad_args" && failure.message == OLD_BAD_ARGS =>
        {
            OLD_MAC.to_owned()
        }
        _ => words(error),
    }
}

fn words(error: EloError) -> String {
    match error {
        EloError::Refused(failure) => failure.message,
        EloError::Closed
        | EloError::Bye(_)
        | EloError::Io(_)
        | EloError::Silent
        | EloError::Replaced => LINK_DOWN.to_owned(),
        EloError::TimedOut => NO_ANSWER.to_owned(),
        EloError::NotSignable => NOT_SIGNABLE.to_owned(),
        EloError::TooLong | EloError::BadLine | EloError::OtherVersion | EloError::BadResult => {
            UNKNOWN_ANSWER.to_owned()
        }
    }
}

pub const LATE_LINE: &str = "Aprovação pelo elo: o prazo venceu antes de a assinatura sair.";

pub fn agents_in(command: &Command) -> usize {
    match command {
        Command::CrossingToWindowsBatch(Sessions { sessions }) => sessions.len(),
        Command::SessionStart(_)
        | Command::SessionStop(_)
        | Command::SessionMessage(_)
        | Command::CrossingToWindows(_)
        | Command::CrossingToMac(_) => 1,
        Command::MacStatus(_)
        | Command::MacSessions(_)
        | Command::MacSeats(_)
        | Command::MacPresets(_)
        | Command::MacHistory(_)
        | Command::MacSettings(_)
        | Command::BuildPending(_)
        | Command::MacStuck(_)
        | Command::EloChallenge(_)
        | Command::EloPing(_)
        | Command::EloComputer(_)
        | Command::EloPair(_)
        | Command::MacPark(_)
        | Command::MacResume(_)
        | Command::BuildApprove(_)
        | Command::BuildDeny(_) => 0,
    }
}

fn batch_words(answer: &str, sessions: &[String]) -> String {
    let outcomes = batch_outcomes(answer, sessions);
    if matches!(outcomes.as_slice(), [MoveOutcome::Unread]) {
        return "não deu pra ler quem veio".to_owned();
    }
    let count =
        |wanted: fn(&MoveOutcome) -> bool| outcomes.iter().filter(|each| wanted(each)).count();
    let crossed = count(|each| matches!(each, MoveOutcome::Done(_)));
    let failed = count(|each| matches!(each, MoveOutcome::Failed(_)));
    let not_tried = count(|each| matches!(each, MoveOutcome::NotTried));
    format!(
        "{crossed} de {} vieram, {failed} falharam, {not_tried} ficaram sem tentar",
        sessions.len()
    )
}

pub fn result_line(command: &Command, result: Result<&str, &EloError>) -> String {
    let what = match (result, command) {
        (Ok(answer), Command::CrossingToWindowsBatch(Sessions { sessions })) => {
            batch_words(answer, sessions)
        }
        (Ok(_), _) => "feito".to_owned(),
        (Err(EloError::Refused(_)), _) => "o Mac recusou".to_owned(),
        (
            Err(
                EloError::Closed
                | EloError::Bye(_)
                | EloError::Io(_)
                | EloError::Silent
                | EloError::Replaced,
            ),
            _,
        ) => "o elo caiu".to_owned(),
        (Err(EloError::TimedOut), _) => "o Mac não respondeu a tempo".to_owned(),
        (Err(EloError::NotSignable), _) => {
            "o Mac mandou uma aprovação que esta Bridge não sabe assinar".to_owned()
        }
        (
            Err(
                EloError::TooLong
                | EloError::BadLine
                | EloError::OtherVersion
                | EloError::BadResult,
            ),
            _,
        ) => "a resposta veio num formato que esta Bridge não conhece".to_owned(),
    };
    format!("Resultado do Mac: {}, {what}.", command.action())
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
    on_event: impl FnMut(Progress) + Send,
) -> MoveOutcome {
    if !kind.offered(&mover.announced()) {
        return MoveOutcome::NotOffered;
    }
    run_command_within(mover, approver, what, &kind.command(), within, on_event).await
}

async fn run_command_within(
    mover: &dyn MacMover,
    approver: &dyn Approver,
    what: String,
    command: &Command,
    within: Duration,
    mut on_event: impl FnMut(Progress) + Send,
) -> MoveOutcome {
    let command = command.clone();
    let challenge = match mover.challenge(&command).await {
        Ok(challenge) => challenge,
        Err(error) => return MoveOutcome::Failed(challenge_words(&command, error)),
    };
    if challenge.message.as_ref() != message_of(&command) {
        return MoveOutcome::Failed(NOT_SIGNABLE.to_owned());
    }
    let deadline = Instant::now() + within;
    let text = match text_to_sign(&command, &challenge) {
        Ok(text) => text,
        Err(error) => return MoveOutcome::Failed(words(error)),
    };
    let ask = ApprovalAsk {
        action: command.action(),
        agents: agents_in(&command),
        what,
        summary: challenge.summary.clone(),
        confirms: confirms(&challenge.signed),
        message: challenge.message.clone(),
        text,
        deadline,
    };
    let Ok(answer) = tokio::time::timeout_at(deadline, approver.approve(ask)).await else {
        approver.note(Level::Info, EXPIRED_LINE);
        return MoveOutcome::Expired;
    };
    let (key, signature) = match answer {
        ApprovalAnswer::Signed { key, signature } => (key, signature),
        ApprovalAnswer::Refused => return MoveOutcome::Refused,
        ApprovalAnswer::Failed(why) => return MoveOutcome::Failed(why),
    };
    if Instant::now() >= deadline {
        approver.note(Level::Info, LATE_LINE);
        return MoveOutcome::Expired;
    }
    let result = mover
        .approved(&command, &key, &challenge.nonce, &signature, &mut on_event)
        .await;
    approver.note(
        Level::Info,
        &result_line(&command, result.as_ref().map(|answer| answer.get())),
    );
    match result {
        Ok(answer) => MoveOutcome::Done(answer.get().to_owned()),
        Err(error @ EloError::Refused(_)) => MoveOutcome::Failed(words(error)),
        Err(error) if matches!(command, Command::SessionMessage(_)) => {
            MoveOutcome::Unanswered(words(error))
        }
        Err(error) => MoveOutcome::Failed(words(error)),
    }
}

pub struct Asked {
    pub kind: MacMove,
    pub name: Option<String>,
}

pub fn numbered(what: String, at: usize, of: usize) -> String {
    if of > 1 {
        format!("{what} ({at} de {of})")
    } else {
        what
    }
}

pub fn batch_title(asked: &[Asked]) -> String {
    match asked {
        [one] => one.kind.what(one.name.as_deref()),
        many => format!("Trazer {} agentes pra cá", many.len()),
    }
}

fn batch_of(asked: &[Asked]) -> Option<Vec<String>> {
    if asked.is_empty() || asked.len() > MAX_BATCH {
        return None;
    }
    asked
        .iter()
        .map(|one| match &one.kind {
            MacMove::ToWindows { session } => Some(session.clone()),
            _ => None,
        })
        .collect()
}

#[derive(Deserialize)]
struct BatchAnswer {
    agents: Vec<BatchAgent>,
}

#[derive(Deserialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
enum BatchAgent {
    Crossed { session: String },
    Failed { session: String, message: String },
    NotTried { session: String },
}

impl BatchAgent {
    fn session(&self) -> &str {
        match self {
            Self::Crossed { session }
            | Self::Failed { session, .. }
            | Self::NotTried { session } => session,
        }
    }
}

pub fn batch_outcomes(answer: &str, sessions: &[String]) -> Vec<MoveOutcome> {
    let unknown = || vec![MoveOutcome::Unread];
    let Ok(read) = serde_json::from_str::<BatchAnswer>(answer) else {
        return unknown();
    };
    let same = read.agents.len() == sessions.len()
        && read
            .agents
            .iter()
            .zip(sessions)
            .all(|(agent, session)| agent.session() == session);
    if !same {
        return unknown();
    }
    read.agents
        .into_iter()
        .map(|agent| match agent {
            BatchAgent::Crossed { .. } => MoveOutcome::Done(answer.to_owned()),
            BatchAgent::Failed { message, .. } => MoveOutcome::Failed(message),
            BatchAgent::NotTried { .. } => MoveOutcome::NotTried,
        })
        .collect()
}

async fn run_batch(
    mover: &dyn MacMover,
    approver: &dyn Approver,
    asked: &[Asked],
    sessions: Vec<String>,
    mut on_event: impl FnMut(usize, Progress) + Send,
) -> Vec<MoveOutcome> {
    let last = asked.len().saturating_sub(1);
    let command = Command::CrossingToWindowsBatch(Sessions {
        sessions: sessions.clone(),
    });
    let outcome = run_command_within(
        mover,
        approver,
        batch_title(asked),
        &command,
        APPROVE_WITHIN,
        |event: Progress| {
            let agent = event
                .agent
                .and_then(|agent| usize::try_from(agent).ok())
                .and_then(|agent| agent.checked_sub(1))
                .unwrap_or(0)
                .min(last);
            on_event(agent, event);
        },
    )
    .await;
    match outcome {
        MoveOutcome::Done(answer) => batch_outcomes(&answer, &sessions),
        other => vec![other],
    }
}

pub async fn run_moves(
    mover: &dyn MacMover,
    approver: &dyn Approver,
    asked: &[Asked],
    mut on_event: impl FnMut(usize, Progress) + Send,
) -> Vec<MoveOutcome> {
    if let Some(sessions) = batch_of(asked)
        && mover
            .announced()
            .iter()
            .any(|action| action == BATCH_ACTION)
    {
        return run_batch(mover, approver, asked, sessions, on_event).await;
    }
    let mut outcomes = Vec::new();
    for (index, one) in asked.iter().enumerate() {
        let what = numbered(one.kind.what(one.name.as_deref()), index + 1, asked.len());
        let outcome = run_move(mover, approver, what, &one.kind, |event| {
            on_event(index, event)
        })
        .await;
        let stop = !matches!(outcome, MoveOutcome::Done(_));
        outcomes.push(outcome);
        if stop {
            break;
        }
    }
    outcomes
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveStep {
    pub agent: usize,
    pub agents: usize,
    pub step: String,
    pub done: u32,
    pub of: u32,
}

impl MoveStep {
    pub fn of_agent(agent: usize, agents: usize, progress: Progress) -> Self {
        Self {
            agent: agent + 1,
            agents,
            step: progress.step,
            done: progress.done,
            of: progress.of,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum MoveResult {
    Done,
    NotOffered,
    Refused,
    Expired,
    Failed { why: String },
    NotTried,
    Unread,
}

impl From<MoveOutcome> for MoveResult {
    fn from(outcome: MoveOutcome) -> Self {
        match outcome {
            MoveOutcome::Done(_) => Self::Done,
            MoveOutcome::NotOffered => Self::NotOffered,
            MoveOutcome::Refused => Self::Refused,
            MoveOutcome::Expired => Self::Expired,
            MoveOutcome::Failed(why) | MoveOutcome::Unanswered(why) => Self::Failed { why },
            MoveOutcome::NotTried => Self::NotTried,
            MoveOutcome::Unread => Self::Unread,
        }
    }
}
