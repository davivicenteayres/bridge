use std::future::Future;
use std::io;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tokio::io::{AsyncRead, AsyncWrite, BufReader, split};
use tokio::sync::watch;

use super::client::{EloClient, EloError, connect};

pub const FIRST_RETRY: Duration = Duration::from_secs(1);
pub const LAST_RETRY: Duration = Duration::from_secs(30);

pub trait Pipe: AsyncRead + AsyncWrite + Unpin + Send {
    fn wait(&mut self) -> impl Future<Output = io::Result<()>> + Send;
    fn release(&mut self) -> io::Result<()>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EloLinkState {
    NaoLigado,
    Procurando,
    Ligado,
}

pub struct EloLink {
    state: watch::Sender<EloLinkState>,
    client: Mutex<Option<EloClient>>,
    ended: Mutex<Option<EloError>>,
}

impl Default for EloLink {
    fn default() -> Self {
        Self {
            state: watch::Sender::new(EloLinkState::NaoLigado),
            client: Mutex::new(None),
            ended: Mutex::new(None),
        }
    }
}

impl EloLink {
    pub fn for_demo() -> Self {
        let link = Self::default();
        link.state.send_replace(EloLinkState::Ligado);
        link
    }

    pub fn state(&self) -> EloLinkState {
        *self.state.borrow()
    }

    pub fn watch(&self) -> watch::Receiver<EloLinkState> {
        self.state.subscribe()
    }

    pub fn client(&self) -> Option<EloClient> {
        self.client
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn last_end(&self) -> Option<EloError> {
        self.ended
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set_client(&self, client: Option<EloClient>) {
        *self.client.lock().unwrap_or_else(PoisonError::into_inner) = client;
    }

    fn set_ended(&self, why: EloError) {
        *self.ended.lock().unwrap_or_else(PoisonError::into_inner) = Some(why);
    }

    pub async fn run<P: Pipe>(&self, mut pipe: P, bridge: &str) {
        let mut retry = FIRST_RETRY;
        loop {
            self.state.send_replace(EloLinkState::NaoLigado);
            if let Err(error) = pipe.wait().await {
                self.set_ended(EloError::Io(error.kind()));
                if pipe.release().is_err() {
                    // The wait already failed; the backoff below is what retries, whatever release says.
                }
                tokio::time::sleep(retry).await;
                retry = (retry * 2).min(LAST_RETRY);
                continue;
            }
            self.state.send_replace(EloLinkState::Procurando);
            let (reader, writer) = split(pipe);
            let (why, reader, writer) = match connect(BufReader::new(reader), writer, bridge).await
            {
                Ok((client, connection)) => {
                    self.set_client(Some(client));
                    self.state.send_replace(EloLinkState::Ligado);
                    retry = FIRST_RETRY;
                    let ended = connection.serve().await;
                    self.set_client(None);
                    self.state.send_replace(EloLinkState::NaoLigado);
                    ended
                }
                Err(failed) => failed,
            };
            self.set_ended(why);
            pipe = reader.into_inner().unsplit(writer);
            if let Err(error) = pipe.release() {
                self.set_ended(EloError::Io(error.kind()));
                tokio::time::sleep(retry).await;
                retry = (retry * 2).min(LAST_RETRY);
            }
        }
    }
}
