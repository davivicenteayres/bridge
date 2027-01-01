use std::future::Future;
use std::time::Duration;

use aws_lc_rs::digest::{SHA256, digest};
use reqwest::redirect::Policy;
use reqwest::{Client, RequestBuilder};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tokio::time::{sleep, timeout};

use crate::confirm::Role;
use crate::join::{LASTS_SECONDS, Session, Side};
use crate::joining::{MAX_MESSAGE_BYTES, Wire};
use crate::order::encoded;
use crate::peers::MachineId;
use crate::trust;

#[cfg(test)]
pub(crate) mod tests;

pub const HEADER: &str = "kiwibridge-accounts-v1";
const ANSWER_LIFE: Duration = Duration::from_secs(10);
const LONGEST_ANSWER: usize = 512 * 1024;
const FIRST_TRIES: usize = 3;
const ASKS_EVERY: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServerError {
    NoAnswer,
    Strange,
    Refused(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unanswered {
    NeverSent(ServerError),
    Sent(ServerError),
}

pub struct Call {
    pub path: String,
    pub signed: Option<Signed>,
}

pub struct Signed {
    pub from: String,
    pub nonce: String,
    pub signature: String,
    pub body: Vec<u8>,
}

pub struct Said {
    pub is_good: bool,
    pub body: Vec<u8>,
}

pub trait Line {
    fn call(&self, call: Call) -> impl Future<Output = Option<Said>>;
}

pub struct Web {
    client: Client,
    place: String,
}

pub struct Server<L, S> {
    line: L,
    name: String,
    ours: MachineId,
    sign: S,
    every: Duration,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Meet {
    TwoOthers(Vec<Short>),
    Met {
        session: Session,
        side: Side,
        with: Short,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum System {
    Mac,
    Windows,
    Linux,
    #[serde(other)]
    Unknown,
}

impl System {
    pub const fn here() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::Mac
        } else {
            Self::Linux
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Short {
    pub number: u64,
    pub since: u64,
    pub says_it_is: System,
    pub entered_by_code: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", tag = "state")]
enum Joining {
    Waiting,
    TwoOthers {
        others: Vec<Short>,
    },
    Met {
        session: MachineId,
        side: SaidSide,
        with: Short,
        message: Option<Bytes>,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum SaidSide {
    A,
    B,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Bytes(#[serde(with = "encoded")] pub(crate) Vec<u8>);

#[derive(Serialize)]
struct Join {
    role: &'static str,
}

#[derive(Serialize)]
struct JoinNext {
    seen: usize,
}

#[derive(Serialize)]
struct JoinSend {
    turn: usize,
    message: Bytes,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Nothing {}

#[derive(Deserialize)]
struct Error {
    error: String,
}

impl Web {
    pub fn new(place: &str) -> Option<Self> {
        let client = trust::client()
            .ok()?
            .https_only(true)
            .redirect(Policy::none())
            .timeout(ANSWER_LIFE)
            .user_agent("KiwiBridge")
            .build();
        Some(Self {
            client: client.ok()?,
            place: place.to_owned(),
        })
    }
}

impl Line for Web {
    async fn call(&self, call: Call) -> Option<Said> {
        let place = format!("{}{}", self.place, call.path);
        let request = match call.signed {
            None => self.client.get(place),
            Some(signed) => self
                .client
                .post(place)
                .header("x-bridge-from", signed.from)
                .header("x-bridge-nonce", signed.nonce)
                .header("x-bridge-signature", signed.signature)
                .body(signed.body),
        };
        trust::apart(answered(request)).await?
    }
}

async fn answered(request: RequestBuilder) -> Option<Said> {
    let mut answer = request.send().await.ok()?;
    if answer.status().is_server_error() {
        return None;
    }
    let is_good = answer.status().is_success();
    let mut body = Vec::new();
    while let Some(chunk) = answer.chunk().await.ok()? {
        if body.len() + chunk.len() > LONGEST_ANSWER {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    Some(Said { is_good, body })
}

impl<L: Line, S: Fn(&str) -> Vec<u8>> Server<L, S> {
    pub const fn new(line: L, name: String, ours: MachineId, sign: S) -> Self {
        Self {
            line,
            name,
            ours,
            sign,
            every: ASKS_EVERY,
        }
    }

    pub async fn ask<T: DeserializeOwned>(
        &self,
        action: &str,
        what: &impl Serialize,
    ) -> Result<T, ServerError> {
        self.ask_once(action, what).await.map_err(|it| match it {
            Unanswered::NeverSent(why) | Unanswered::Sent(why) => why,
        })
    }

    pub async fn ask_once<T: DeserializeOwned>(
        &self,
        action: &str,
        what: &impl Serialize,
    ) -> Result<T, Unanswered> {
        let call = self.signed(action, what).await;
        let call = call.map_err(Unanswered::NeverSent)?;
        self.sent(call).await.map_err(Unanswered::Sent)
    }

    async fn signed(&self, action: &str, what: &impl Serialize) -> Result<Call, ServerError> {
        let nonce = Call {
            path: "/v1/nonce".to_owned(),
            signed: None,
        };
        let nonce = self.line.call(nonce).await.ok_or(ServerError::NoAnswer)?;
        let nonce = String::from_utf8(nonce.body).map_err(|_| ServerError::Strange)?;
        let is_hex = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
        if nonce.len() > 256 || !nonce.bytes().all(is_hex) {
            return Err(ServerError::Strange);
        }
        let body = serde_json::to_vec(what).map_err(|_| ServerError::Strange)?;
        let text = signed_text(&self.name, self.ours, action, &body, &nonce);
        Ok(Call {
            path: format!("/v1/{action}"),
            signed: Some(Signed {
                from: self.ours.to_string(),
                nonce,
                signature: hex(&(self.sign)(&text)),
                body,
            }),
        })
    }

    async fn sent<T: DeserializeOwned>(&self, call: Call) -> Result<T, ServerError> {
        let said = self.line.call(call).await.ok_or(ServerError::NoAnswer)?;
        if said.is_good {
            return serde_json::from_slice(&said.body).map_err(|_| ServerError::Strange);
        }
        let error = serde_json::from_slice::<Error>(&said.body);
        Err(match error {
            Ok(it) if it.error == "usedNonce" => ServerError::NoAnswer,
            Ok(it) => ServerError::Refused(it.error),
            Err(_) => ServerError::Strange,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub const fn ours(&self) -> MachineId {
        self.ours
    }

    pub fn sign(&self, text: &str) -> Vec<u8> {
        (self.sign)(text)
    }

    pub async fn meet(&self, role: Role, waits: impl Fn()) -> Result<Meet, ServerError> {
        let whole = Duration::from_secs(LASTS_SECONDS);
        let met = timeout(whole, self.wait_to_meet(role, waits)).await;
        met.unwrap_or_else(|_| Err(ServerError::Refused("expired".to_owned())))
    }

    pub async fn give_up(&self) -> Result<(), ServerError> {
        let Nothing {} = self.ask("join-give-up", &Nothing {}).await?;
        Ok(())
    }

    pub const fn wire(&self) -> ServerWire<'_, L, S> {
        ServerWire {
            server: self,
            sent: 0,
            seen: 0,
        }
    }

    async fn wait_to_meet(&self, role: Role, waits: impl Fn()) -> Result<Meet, ServerError> {
        let role = match role {
            Role::Controls => "controls",
            Role::Receives => "receives",
        };
        let mut said = self.ask("join", &Join { role }).await;
        let (mut has_answered, mut tries) = (false, 1);
        loop {
            if said.is_ok() && !has_answered {
                has_answered = true;
                waits();
            }
            match said {
                Ok(Joining::TwoOthers { others }) => return Ok(Meet::TwoOthers(others)),
                Ok(Joining::Met {
                    session,
                    side,
                    with,
                    ..
                }) => {
                    return Ok(Meet::Met {
                        session: Session(*session.bytes()),
                        side: match side {
                            SaidSide::A => Side::A,
                            SaidSide::B => Side::B,
                        },
                        with,
                    });
                }
                Ok(Joining::Waiting) => {}
                Err(ServerError::NoAnswer) if has_answered || tries < FIRST_TRIES => tries += 1,
                Err(why) => return Err(why),
            }
            sleep(self.every).await;
            said = self.ask("join-next", &JoinNext { seen: 0 }).await;
            if matches!(&said, Err(ServerError::Refused(why)) if why == "joinNotOpen") {
                said = self.ask("join", &Join { role }).await;
            }
        }
    }
}

pub struct ServerWire<'a, L, S> {
    server: &'a Server<L, S>,
    sent: usize,
    seen: usize,
}

impl<L: Line, S: Fn(&str) -> Vec<u8>> Wire for ServerWire<'_, L, S> {
    async fn send(&mut self, message: Vec<u8>) -> Option<()> {
        let send = JoinSend {
            turn: self.sent,
            message: Bytes(message),
        };
        loop {
            match self.server.ask("join-send", &send).await {
                Ok(Nothing {}) => {
                    self.sent += 1;
                    return Some(());
                }
                Err(ServerError::NoAnswer) => sleep(self.server.every).await,
                Err(_) => return None,
            }
        }
    }

    async fn receive(&mut self) -> Option<Vec<u8>> {
        loop {
            let next = JoinNext { seen: self.seen };
            match self.server.ask("join-next", &next).await {
                Ok(Joining::Met {
                    message: Some(Bytes(message)),
                    ..
                }) if message.len() <= MAX_MESSAGE_BYTES => {
                    self.seen += 1;
                    return Some(message);
                }
                Ok(Joining::Met { message: None, .. }) | Err(ServerError::NoAnswer) => {
                    sleep(self.server.every).await;
                }
                _ => return None,
            }
        }
    }
}

fn signed_text(server: &str, from: MachineId, action: &str, body: &[u8], nonce: &str) -> String {
    let body = hex(digest(&SHA256, body).as_ref());
    format!("{HEADER}\nserver:{server}\nfrom:{from}\naction:{action}\nbody:{body}\nnonce:{nonce}\n")
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
impl<L, S> Server<L, S> {
    pub const fn line(&self) -> &L {
        &self.line
    }

    pub const fn line_mut(&mut self) -> &mut L {
        &mut self.line
    }

    pub const fn hurried(mut self) -> Self {
        self.every = Duration::from_millis(20);
        self
    }
}

#[cfg(test)]
impl Web {
    pub fn plain(place: &str) -> Self {
        let mut headers = reqwest::header::HeaderMap::new();
        let address = reqwest::header::HeaderValue::from_static("192.0.2.1");
        headers.insert("x-forwarded-for", address);
        let client = Client::builder().default_headers(headers).build().unwrap();
        Self {
            client,
            place: place.to_owned(),
        }
    }
}
