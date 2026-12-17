use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use tokio::io::{AsyncBufRead, AsyncWrite, AsyncWriteExt};

use super::approval::signed_text;
use super::command::{Command, Pair};
use super::lines::{LineError, MAX_LINE, ascii_json, read_line};
use super::pair::pair_code;

pub const VERSION: u32 = 1;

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
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Challenge {
    pub nonce: String,
    pub summary: Vec<String>,
    #[serde(default)]
    pub signed: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MacHello {
    pub bridge: String,
    pub actions: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum EloError {
    Closed,
    TooLong,
    BadLine,
    OtherVersion,
    Bye(String),
    Refused(Failure),
    BadResult,
    NotSignable,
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

pub struct EloClient<R, W> {
    reader: R,
    writer: W,
    next: u64,
    mac: MacHello,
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

impl<R: AsyncBufRead + Unpin, W: AsyncWrite + Unpin> EloClient<R, W> {
    pub async fn start(mut reader: R, mut writer: W, bridge: &str) -> Result<Self, EloError> {
        let mac = match incoming(&read_line(&mut reader).await?)? {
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
        write_line(&mut writer, &hello).await?;
        Ok(Self {
            reader,
            writer,
            next: 1,
            mac,
        })
    }

    pub fn mac(&self) -> &MacHello {
        &self.mac
    }

    pub async fn ask_raw(
        &mut self,
        command: &Command,
        approval: Option<&Approval>,
        mut on_event: impl FnMut(Progress),
    ) -> Result<Box<RawValue>, EloError> {
        let id = format!("w-{}", self.next);
        self.next += 1;
        write_line(
            &mut self.writer,
            &Request {
                elo: VERSION,
                kind: "request",
                id: &id,
                command,
                approval,
            },
        )
        .await?;
        loop {
            match incoming(&read_line(&mut self.reader).await?)? {
                Incoming::Response {
                    id: answered,
                    ok,
                    result,
                    error,
                } if answered.as_deref() == Some(id.as_str()) || answered.is_none() => {
                    if ok && answered.is_some() {
                        return result.ok_or(EloError::BadResult);
                    }
                    return Err(EloError::Refused(error.ok_or(EloError::BadResult)?));
                }
                Incoming::Event { id: about, event } if about == id => on_event(event),
                Incoming::Bye { reason } => return Err(EloError::Bye(reason)),
                Incoming::Hello { .. } => return Err(EloError::BadLine),
                Incoming::Response { .. } | Incoming::Event { .. } => {}
            }
        }
    }

    pub async fn ask<T: DeserializeOwned>(&mut self, command: &Command) -> Result<T, EloError> {
        let raw = self.ask_raw(command, None, |_| {}).await?;
        serde_json::from_str(raw.get()).map_err(|_| EloError::BadResult)
    }

    pub async fn challenge(&mut self, command: &Command) -> Result<Challenge, EloError> {
        self.ask(&Command::EloChallenge(Box::new(command.clone())))
            .await
    }

    pub async fn approved(
        &mut self,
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

    pub async fn pair(&mut self, key: &str, spki: &[u8]) -> Result<String, EloError> {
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

async fn write_line<W: AsyncWrite + Unpin>(
    writer: &mut W,
    value: &impl Serialize,
) -> Result<(), EloError> {
    let json = serde_json::to_string(value).map_err(|_| EloError::BadLine)?;
    let mut line = ascii_json(&json);
    if line.len() > MAX_LINE {
        return Err(EloError::TooLong);
    }
    line.push('\n');
    writer
        .write_all(line.as_bytes())
        .await
        .map_err(|e| EloError::Io(e.kind()))?;
    writer.flush().await.map_err(|e| EloError::Io(e.kind()))
}
