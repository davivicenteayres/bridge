use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::time::Instant;

use serde_json::value::RawValue;
use tokio::io::{AsyncBufRead, AsyncWrite, AsyncWriteExt};
use tokio::sync::{Mutex, mpsc, oneshot};

use super::approval::signed_text;
use super::command::{Command, NoArgs, Pair, Spoken};
use super::lines::{LineError, MAX_LINE, ascii_json, read_line};
use super::message::Message;
use super::pair::pair_code;
use crate::language::{self, Language};

pub const VERSION: u32 = 1;
pub const QUIET: Duration = Duration::from_secs(120);
pub const PING_EVERY: Duration = Duration::from_secs(30);
pub const HELLO_WAIT: Duration = Duration::from_secs(10);
pub const LIFE_WAIT: Duration = Duration::from_secs(40);
pub const REPLACED: &str = "replaced";

#[derive(Debug)]
pub struct Replace(pub oneshot::Sender<bool>);

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Failure {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Progress {
    pub step: String,
    pub done: u32,
    pub of: u32,
    #[serde(default)]
    pub agent: Option<u32>,
    #[serde(default)]
    pub agents: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Challenge {
    pub nonce: String,
    pub summary: Vec<String>,
    pub signed: Vec<String>,
    #[serde(default)]
    pub message: Option<Message>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MacHello {
    pub bridge: String,
    pub actions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EloError {
    Closed,
    TooLong,
    BadLine,
    OtherVersion,
    Bye(String),
    Refused(Failure),
    BadResult,
    NotSignable,
    TimedOut,
    Silent,
    Replaced,
    Io(std::io::ErrorKind),
}

impl From<LineError> for EloError {
    fn from(error: LineError) -> Self {
        match error {
            LineError::Closed => Self::Closed,
            LineError::TooLong => Self::TooLong,
            LineError::NotUtf8 => Self::BadLine,
            LineError::Io(kind) => Self::Io(kind),
        }
    }
}

enum Incoming {
    Hello {
        side: String,
        bridge: String,
        actions: Vec<String>,
    },
    Response {
        id: Option<String>,
        ok: bool,
        result: Option<Box<RawValue>>,
        error: Option<Failure>,
    },
    Event {
        id: String,
        event: Progress,
    },
    Bye {
        reason: String,
    },
}

#[derive(Deserialize)]
struct Line {
    elo: u32,
    #[serde(rename = "type")]
    kind: String,
    id: Option<String>,
    ok: Option<bool>,
    result: Option<Box<RawValue>>,
    error: Option<Failure>,
    event: Option<Progress>,
    side: Option<String>,
    bridge: Option<String>,
    actions: Option<Vec<String>>,
    reason: Option<String>,
}

#[derive(Serialize)]
struct Hello<'a> {
    elo: u32,
    #[serde(rename = "type")]
    kind: &'static str,
    side: &'static str,
    bridge: &'a str,
}

#[derive(Serialize)]
struct Goodbye<'a> {
    elo: u32,
    #[serde(rename = "type")]
    kind: &'static str,
    reason: &'a str,
}

#[derive(Serialize)]
pub struct Approval {
    pub key: String,
    pub nonce: String,
    pub signature: String,
}

#[derive(Serialize)]
struct Request<'a> {
    elo: u32,
    #[serde(rename = "type")]
    kind: &'static str,
    id: &'a str,
    #[serde(flatten)]
    command: &'a Command,
    #[serde(skip_serializing_if = "Option::is_none")]
    approval: Option<&'a Approval>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Paired {
    pair_nonce: String,
}

type Answer = Result<Box<RawValue>, EloError>;

struct Asked {
    id: String,
    line: String,
    answer: oneshot::Sender<Answer>,
    events: mpsc::UnboundedSender<Progress>,
}

struct Waiting {
    id: String,
    answer: oneshot::Sender<Answer>,
    events: mpsc::UnboundedSender<Progress>,
}

#[derive(Clone)]
pub struct EloClient {
    asks: mpsc::Sender<Asked>,
    next: Arc<AtomicU64>,
    turn: Arc<Mutex<Language>>,
    mac: Arc<MacHello>,
    quiet: Duration,
}

enum Heard {
    Step(Progress),
    Done(Result<Answer, oneshot::error::RecvError>),
}

async fn wake(alarm: Option<Instant>) {
    match alarm {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

async fn given_up(waiting: &mut Option<Waiting>) {
    match waiting {
        Some(w) => w.answer.closed().await,
        None => std::future::pending().await,
    }
}

pub struct EloConnection<R, W> {
    reader: R,
    writer: W,
    asks: mpsc::Receiver<Asked>,
    next: Arc<AtomicU64>,
    pings: bool,
}

fn incoming(text: &str) -> Result<Incoming, EloError> {
    let line: Line = serde_json::from_str(text).map_err(|_| EloError::BadLine)?;
    if line.elo != VERSION {
        return Err(EloError::OtherVersion);
    }
    let incoming = match line.kind.as_str() {
        "hello" => line
            .side
            .zip(line.bridge)
            .zip(line.actions)
            .map(|((side, bridge), actions)| Incoming::Hello {
                side,
                bridge,
                actions,
            }),
        "response" => line.ok.map(|ok| Incoming::Response {
            id: line.id,
            ok,
            result: line.result,
            error: line.error,
        }),
        "event" => line
            .id
            .zip(line.event)
            .map(|(id, event)| Incoming::Event { id, event }),
        "bye" => line.reason.map(|reason| Incoming::Bye { reason }),
        _ => None,
    };
    incoming.ok_or(EloError::BadLine)
}

pub async fn connect<R, W>(
    reader: R,
    writer: W,
    bridge: &str,
) -> Result<(EloClient, EloConnection<R, W>), (EloError, R, W)>
where
    R: AsyncBufRead + Unpin,
    W: AsyncWrite + Unpin,
{
    connect_within(reader, writer, bridge, None).await
}

pub async fn connect_within<R, W>(
    mut reader: R,
    mut writer: W,
    bridge: &str,
    wait: Option<Duration>,
) -> Result<(EloClient, EloConnection<R, W>), (EloError, R, W)>
where
    R: AsyncBufRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let greeting = greet(&mut reader, &mut writer, bridge);
    let greeted = match wait {
        Some(wait) => tokio::time::timeout(wait, greeting)
            .await
            .unwrap_or(Err(EloError::TimedOut)),
        None => greeting.await,
    };
    match greeted {
        Ok(client_and_asks) => {
            let (client, asks) = client_and_asks;
            let pings = client.mac.actions.iter().any(|action| action == "elo.ping");
            let next = Arc::clone(&client.next);
            Ok((
                client,
                EloConnection {
                    reader,
                    writer,
                    asks,
                    next,
                    pings,
                },
            ))
        }
        Err(error) => Err((error, reader, writer)),
    }
}

async fn greet<R, W>(
    reader: &mut R,
    writer: &mut W,
    bridge: &str,
) -> Result<(EloClient, mpsc::Receiver<Asked>), EloError>
where
    R: AsyncBufRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let mac = match incoming(&read_line(reader).await?)? {
        Incoming::Hello {
            side,
            bridge,
            actions,
        } if side == "mac" => MacHello { bridge, actions },
        Incoming::Bye { reason } => return Err(EloError::Bye(reason)),
        _ => return Err(EloError::BadLine),
    };
    let hello = Hello {
        elo: VERSION,
        kind: "hello",
        side: "windows",
        bridge,
    };
    send(writer, &line_of(&hello)?).await?;
    let (asks, asked) = mpsc::channel(1);
    let client = EloClient {
        asks,
        next: Arc::new(AtomicU64::new(1)),
        turn: Arc::new(Mutex::new(Language::Pt)),
        mac: Arc::new(mac),
        quiet: QUIET,
    };
    Ok((client, asked))
}

impl<R: AsyncBufRead + Unpin, W: AsyncWrite + Unpin> EloConnection<R, W> {
    pub fn into_parts(self) -> (R, W) {
        (self.reader, self.writer)
    }

    pub async fn serve(self) -> (EloError, R, W) {
        let (_, orders) = mpsc::channel(1);
        self.serve_replaceable(orders).await
    }

    pub async fn serve_replaceable(self, mut orders: mpsc::Receiver<Replace>) -> (EloError, R, W) {
        let Self {
            mut reader,
            mut writer,
            mut asks,
            next,
            pings,
        } = self;
        let (lines, mut heard) = mpsc::channel(8);
        let reading = async {
            loop {
                let line = read_line(&mut reader).await;
                let ended = line.is_err();
                if lines.send(line).await.is_err() || ended {
                    return;
                }
            }
        };
        let handling = async {
            let mut waiting: Option<Waiting> = None;
            let mut ping: Option<(String, Instant)> = None;
            let mut probe: Option<(Instant, oneshot::Sender<bool>)> = None;
            let mut ordered = true;
            let mut quiet_since = Instant::now();
            let ended = loop {
                let alarm = match (&ping, &waiting) {
                    _ if !pings => None,
                    (Some((_, deadline)), _) => Some(*deadline),
                    (None, None) => Some(quiet_since + PING_EVERY),
                    (None, Some(_)) => None,
                };
                tokio::select! {
                    line = heard.recv() => {
                        let Some(line) = line else { break EloError::Closed };
                        if line.is_ok()
                            && let Some((_, decided)) = probe.take()
                        {
                            let _ = decided.send(false);
                        }
                        let next = line.map_err(EloError::from).and_then(|text| incoming(&text));
                        match next {
                            Ok(Incoming::Response { id: None, error, .. }) => {
                                break error.map_or(EloError::BadLine, EloError::Refused);
                            }
                            Ok(Incoming::Response { id: Some(id), ok, result, error }) => {
                                if ping.take_if(|(asked, _)| *asked == id).is_some() {
                                    quiet_since = Instant::now();
                                } else if let Some(w) = waiting.take_if(|w| w.id == id) {
                                    quiet_since = Instant::now();
                                    let answer = match (ok, result, error) {
                                        (true, Some(result), _) => Ok(result),
                                        (false, _, Some(failure)) => Err(EloError::Refused(failure)),
                                        _ => Err(EloError::BadResult),
                                    };
                                    let _ = w.answer.send(answer);
                                }
                            }
                            Ok(Incoming::Event { id, event }) => {
                                if let Some(w) = waiting.as_ref().filter(|w| w.id == id) {
                                    let _ = w.events.send(event);
                                }
                            }
                            Ok(Incoming::Bye { reason }) => break EloError::Bye(reason),
                            Ok(Incoming::Hello { .. }) => break EloError::BadLine,
                            Err(error) => break error,
                        }
                    }
                    order = orders.recv(), if ordered && probe.is_none() => {
                        let Some(Replace(decided)) = order else {
                            ordered = false;
                            continue;
                        };
                        if waiting.is_none() {
                            let _ = send(&mut writer, &goodbye()).await;
                            let _ = decided.send(true);
                            break EloError::Replaced;
                        }
                        probe = Some((Instant::now() + LIFE_WAIT, decided));
                    }
                    () = wake(probe.as_ref().map(|(deadline, _)| *deadline)) => {
                        let _ = send(&mut writer, &goodbye()).await;
                        if let Some((_, decided)) = probe.take() {
                            let _ = decided.send(true);
                        }
                        break EloError::Replaced;
                    }
                    () = given_up(&mut waiting) => {
                        waiting = None;
                        quiet_since = Instant::now();
                    }
                    () = wake(alarm) => {
                        if ping.is_some() {
                            break EloError::Silent;
                        }
                        let id = format!("w-{}", next.fetch_add(1, Ordering::Relaxed));
                        let line = line_of(&Request {
                            elo: VERSION,
                            kind: "request",
                            id: &id,
                            command: &Command::EloPing(NoArgs {}),
                            approval: None,
                        });
                        if let Err(error) = match line {
                            Ok(line) => send(&mut writer, &line).await,
                            Err(error) => Err(error),
                        } {
                            break error;
                        }
                        ping = Some((id, Instant::now() + QUIET));
                    }
                    asked = asks.recv(), if waiting.is_none() => {
                        let Some(asked) = asked else { break EloError::Closed };
                        if let Err(error) = send(&mut writer, &asked.line).await {
                            let _ = asked.answer.send(Err(error.clone()));
                            break error;
                        }
                        waiting = Some(Waiting { id: asked.id, answer: asked.answer, events: asked.events });
                    }
                }
            };
            if let Some(w) = waiting {
                let _ = w.answer.send(Err(ended.clone()));
            }
            ended
        };
        let ended = {
            tokio::pin!(reading);
            tokio::pin!(handling);
            tokio::select! {
                () = &mut reading => handling.await,
                ended = &mut handling => ended,
            }
        };
        (ended, reader, writer)
    }
}

impl EloClient {
    pub fn mac(&self) -> &MacHello {
        &self.mac
    }

    #[must_use]
    pub fn quiet_after(mut self, quiet: Duration) -> Self {
        self.quiet = quiet;
        self
    }

    pub async fn ask_raw(
        &self,
        command: &Command,
        approval: Option<&Approval>,
        on_event: impl FnMut(Progress),
    ) -> Result<Box<RawValue>, EloError> {
        self.ask_speaking(language::now(), command, approval, on_event)
            .await
    }

    pub(super) async fn ask_speaking(
        &self,
        speaks: Language,
        command: &Command,
        approval: Option<&Approval>,
        on_event: impl FnMut(Progress),
    ) -> Result<Box<RawValue>, EloError> {
        let mut told = self.turn.lock().await;
        if *told != speaks && self.mac.actions.iter().any(|it| it == "elo.language") {
            let says = Command::EloLanguage(Spoken {
                language: speaks.code().to_owned(),
            });
            match self.asks_now(&says, None, |_| {}).await {
                Ok(_) | Err(EloError::Refused(_)) => {}
                Err(why) => return Err(why),
            }
            *told = speaks;
        }
        self.asks_now(command, approval, on_event).await
    }

    async fn asks_now(
        &self,
        command: &Command,
        approval: Option<&Approval>,
        mut on_event: impl FnMut(Progress),
    ) -> Result<Box<RawValue>, EloError> {
        let id = format!("w-{}", self.next.fetch_add(1, Ordering::Relaxed));
        let line = line_of(&Request {
            elo: VERSION,
            kind: "request",
            id: &id,
            command,
            approval,
        })?;
        let (answer, mut answered) = oneshot::channel();
        let (events, mut progress) = mpsc::unbounded_channel();
        self.asks
            .send(Asked {
                id,
                line,
                answer,
                events,
            })
            .await
            .map_err(|_| EloError::Closed)?;
        loop {
            let heard = tokio::time::timeout(self.quiet, async {
                tokio::select! {
                    biased;
                    Some(step) = progress.recv() => Heard::Step(step),
                    answer = &mut answered => Heard::Done(answer),
                }
            })
            .await;
            match heard {
                Err(_) => return Err(EloError::TimedOut),
                Ok(Heard::Step(step)) => on_event(step),
                Ok(Heard::Done(answer)) => {
                    while let Ok(step) = progress.try_recv() {
                        on_event(step);
                    }
                    return answer.unwrap_or(Err(EloError::Closed));
                }
            }
        }
    }

    pub async fn ask<T: DeserializeOwned>(&self, command: &Command) -> Result<T, EloError> {
        let raw = self.ask_raw(command, None, |_| {}).await?;
        serde_json::from_str(raw.get()).map_err(|_| EloError::BadResult)
    }

    pub async fn challenge(&self, command: &Command) -> Result<Challenge, EloError> {
        self.ask(&Command::EloChallenge(Box::new(command.clone())))
            .await
    }

    pub async fn approved(
        &self,
        command: &Command,
        key: &str,
        nonce: &str,
        signature: &[u8],
        on_event: impl FnMut(Progress),
    ) -> Result<Box<RawValue>, EloError> {
        let approval = Approval {
            key: key.to_owned(),
            nonce: nonce.to_owned(),
            signature: STANDARD.encode(signature),
        };
        self.ask_raw(command, Some(&approval), on_event).await
    }

    pub async fn pair(&self, key: &str, spki: &[u8]) -> Result<String, EloError> {
        let command = Command::EloPair(Pair {
            key: key.to_owned(),
            public_key: STANDARD.encode(spki),
        });
        let paired: Paired = self.ask(&command).await?;
        pair_code(spki, &paired.pair_nonce).ok_or(EloError::BadResult)
    }
}

pub fn text_to_sign(command: &Command, challenge: &Challenge) -> Result<String, EloError> {
    signed_text(command, &challenge.signed, &challenge.nonce).ok_or(EloError::NotSignable)
}

fn line_of(value: &impl Serialize) -> Result<String, EloError> {
    let json = serde_json::to_string(value).map_err(|_| EloError::BadLine)?;
    let mut line = ascii_json(&json);
    if line.len() > MAX_LINE {
        return Err(EloError::TooLong);
    }
    line.push('\n');
    Ok(line)
}

fn goodbye() -> String {
    line_of(&Goodbye {
        elo: VERSION,
        kind: "bye",
        reason: REPLACED,
    })
    .unwrap_or_default()
}

async fn send<W: AsyncWrite + Unpin>(writer: &mut W, line: &str) -> Result<(), EloError> {
    writer
        .write_all(line.as_bytes())
        .await
        .map_err(|e| EloError::Io(e.kind()))?;
    writer.flush().await.map_err(|e| EloError::Io(e.kind()))
}
