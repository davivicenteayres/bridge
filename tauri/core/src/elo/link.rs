use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tokio::io::{AsyncRead, AsyncWrite, BufReader, ReadHalf, WriteHalf, split};
use tokio::sync::{mpsc, oneshot, watch};

use super::client::{EloClient, EloConnection, EloError, HELLO_WAIT, Replace, connect_within};
use crate::log::{Area, Level};

pub const REPLACED_LINE: &str =
    "Um relé novo do Mac se apresentou: o de antes recebeu bye (replaced) e foi fechado.";
pub const KEPT_LINE: &str = "Um relé novo do Mac chegou no meio de um pedido, mas o de antes deu sinal de vida: o novo foi recusado.";

type Connection<P> = EloConnection<BufReader<ReadHalf<P>>, WriteHalf<P>>;
type Slot<'a, P> = Pin<Box<dyn Future<Output = Arrival<P>> + Send + 'a>>;

enum Arrival<P> {
    Linked(EloClient, Connection<P>),
    NoWait(P, io::Error),
    NoHello(P, EloError),
}

struct Pending<P> {
    client: EloClient,
    connection: Connection<P>,
    decided: oneshot::Receiver<bool>,
    replacing: bool,
}

async fn refused<P>(pending: &mut Option<Pending<P>>) {
    if let Some(next) = pending.as_mut()
        && !next.replacing
    {
        if !(&mut next.decided).await.unwrap_or(true) {
            return;
        }
        next.replacing = true;
    }
    std::future::pending().await
}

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
    ours: Mutex<Option<Option<String>>>,
    closed: watch::Sender<bool>,
}

impl Default for EloLink {
    fn default() -> Self {
        Self {
            state: watch::Sender::new(EloLinkState::NaoLigado),
            client: Mutex::new(None),
            ended: Mutex::new(None),
            ours: Mutex::new(None),
            closed: watch::Sender::new(false),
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

    pub fn close(&self) {
        self.closed.send_replace(true);
        self.set_client(None);
    }

    pub fn open(&self) {
        self.closed.send_replace(false);
    }

    pub fn is_closed(&self) -> bool {
        *self.closed.borrow()
    }

    pub async fn until(&self, closed: bool) {
        let mut watching = self.closed.subscribe();
        if watching.wait_for(|now| *now == closed).await.is_err() {
            std::future::pending::<()>().await;
        }
    }

    pub fn client(&self) -> Option<EloClient> {
        if self.is_closed() {
            return None;
        }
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

    pub fn we_are(&self, computer: Option<&str>) {
        *self.ours.lock().unwrap_or_else(PoisonError::into_inner) =
            Some(computer.map(str::to_owned));
    }

    pub fn ours(&self) -> Option<Option<String>> {
        self.ours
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

    pub async fn run<P: Pipe + 'static>(&self, first: P, second: P, bridge: &str) {
        tokio::select! {
            biased;
            () = self.until(true) => {}
            () = self.serve_on(first, second, bridge) => {}
        }
        self.set_client(None);
        self.state.send_replace(EloLinkState::NaoLigado);
    }

    async fn serve_on<P: Pipe + 'static>(&self, first: P, second: P, bridge: &str) {
        let mut retry = FIRST_RETRY;
        let mut main = self.waiting(first, bridge, Duration::ZERO);
        let mut spare = self.waiting(second, bridge, Duration::ZERO);
        loop {
            self.state.send_replace(EloLinkState::NaoLigado);
            let (arrival, from_main) = tokio::select! {
                arrival = &mut main => (arrival, true),
                arrival = &mut spare => (arrival, false),
            };
            if !from_main {
                std::mem::swap(&mut main, &mut spare);
            }
            match arrival {
                Arrival::Linked(client, connection) => {
                    retry = FIRST_RETRY;
                    let (mut ended, left) = self
                        .live(client, connection, spare, bridge, &mut retry)
                        .await;
                    let pause = self.release(&mut ended, &mut retry);
                    main = self.waiting(ended, bridge, pause);
                    spare = left;
                }
                missed => {
                    let (pipe, pause) = self.missed(missed, &mut retry, true);
                    main = self.waiting(pipe, bridge, pause);
                }
            }
        }
    }

    fn waiting<'a, P: Pipe + 'a>(
        &'a self,
        pipe: P,
        bridge: &'a str,
        pause: Duration,
    ) -> Slot<'a, P> {
        Box::pin(self.arrive(pipe, bridge, pause))
    }

    async fn arrive<P: Pipe>(&self, mut pipe: P, bridge: &str, pause: Duration) -> Arrival<P> {
        if !pause.is_zero() {
            tokio::time::sleep(pause).await;
        }
        if let Err(error) = pipe.wait().await {
            return Arrival::NoWait(pipe, error);
        }
        if self.state() == EloLinkState::NaoLigado {
            self.state.send_replace(EloLinkState::Procurando);
        }
        let (reader, writer) = split(pipe);
        match connect_within(BufReader::new(reader), writer, bridge, Some(HELLO_WAIT)).await {
            Ok((client, connection)) => Arrival::Linked(client, connection),
            Err((why, reader, writer)) => {
                Arrival::NoHello(reader.into_inner().unsplit(writer), why)
            }
        }
    }

    fn missed<P: Pipe>(
        &self,
        arrival: Arrival<P>,
        retry: &mut Duration,
        idle: bool,
    ) -> (P, Duration) {
        match arrival {
            Arrival::NoWait(mut pipe, error) => {
                if idle {
                    self.set_ended(EloError::Io(error.kind()));
                }
                if pipe.release().is_err() {
                    // The wait already failed; the backoff below is what retries, whatever release says.
                }
                let pause = *retry;
                *retry = (*retry * 2).min(LAST_RETRY);
                (pipe, pause)
            }
            Arrival::NoHello(mut pipe, why) => {
                if idle {
                    self.set_ended(why);
                }
                let pause = self.release(&mut pipe, retry);
                (pipe, pause)
            }
            Arrival::Linked(_, connection) => {
                let (reader, writer) = connection.into_parts();
                let mut pipe = reader.into_inner().unsplit(writer);
                let pause = self.release(&mut pipe, retry);
                (pipe, pause)
            }
        }
    }

    fn release<P: Pipe>(&self, pipe: &mut P, retry: &mut Duration) -> Duration {
        match pipe.release() {
            Ok(()) => Duration::ZERO,
            Err(error) => {
                self.set_ended(EloError::Io(error.kind()));
                let pause = *retry;
                *retry = (*retry * 2).min(LAST_RETRY);
                pause
            }
        }
    }

    async fn live<'a, P: Pipe + 'static>(
        &'a self,
        mut client: EloClient,
        mut connection: Connection<P>,
        mut spare: Slot<'a, P>,
        bridge: &'a str,
        retry: &mut Duration,
    ) -> (P, Slot<'a, P>) {
        loop {
            self.set_client(Some(client.clone()));
            self.state.send_replace(EloLinkState::Ligado);
            let (orders, heard) = mpsc::channel(1);
            let mut serving = Box::pin(connection.serve_replaceable(heard));
            let mut pending: Option<Pending<P>> = None;
            let (why, reader, writer) = loop {
                tokio::select! {
                    ended = &mut serving => break ended,
                    arrival = &mut spare, if pending.is_none() => {
                        if let Arrival::Linked(next, arrived) = arrival {
                            let (decide, decided) = oneshot::channel();
                            if orders.send(Replace(decide)).await.is_err() {
                                // The old link is already ending; the new one takes over when it does.
                            }
                            pending = Some(Pending { client: next, connection: arrived, decided, replacing: false });
                        } else {
                            let (pipe, pause) = self.missed(arrival, retry, false);
                            spare = self.waiting(pipe, bridge, pause);
                        }
                    }
                    () = refused(&mut pending) => {
                        if let Some(next) = pending.take() {
                            crate::log::write(Level::Info, Area::Elo, KEPT_LINE);
                            let (pipe, pause) = self.missed(Arrival::Linked(next.client, next.connection), retry, false);
                            spare = self.waiting(pipe, bridge, pause);
                        }
                    }
                }
            };
            drop(serving);
            self.set_client(None);
            let mut old = reader.into_inner().unsplit(writer);
            if matches!(why, EloError::Replaced) {
                crate::log::write(Level::Info, Area::Elo, REPLACED_LINE);
            }
            self.set_ended(why);
            let Some(next) = pending else {
                self.state.send_replace(EloLinkState::NaoLigado);
                return (old, spare);
            };
            let pause = self.release(&mut old, retry);
            spare = self.waiting(old, bridge, pause);
            client = next.client;
            connection = next.connection;
        }
    }
}
