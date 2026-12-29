use iroh::endpoint::{Connection, RecvStream};
use iroh::{Endpoint, EndpointAddr, RelayUrl};
use tokio::time::timeout;

use super::{ALPN, Answer, PATIENCE, Said, machine_of, stays_in};
use crate::order::{Action, Base64Bytes, Nonce, Order, signed_text};
use crate::peers::MachineId;

const MAX_ANSWER_BYTES: usize = 64 * 1024;

pub trait OrderSigner {
    fn sign(&self, text: &str) -> Option<[u8; 64]>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallError {
    ForeignRelay,
    Late,
    Unreachable(String),
    Closed(Option<u32>),
    NotSigned,
    NotUnderstood,
}

pub struct Caller {
    connection: Connection,
    here: MachineId,
    there: MachineId,
    nonce: Nonce,
}

impl Caller {
    pub async fn dial(
        endpoint: &Endpoint,
        address: EndpointAddr,
        relays: &[RelayUrl],
    ) -> Result<Self, CallError> {
        if !stays_in(relays, &address) {
            return Err(CallError::ForeignRelay);
        }
        let there = MachineId::new(*address.id.as_bytes());
        let connection = timeout(PATIENCE, endpoint.connect(address, ALPN))
            .await
            .map_err(|_| CallError::Late)?
            .map_err(|why| CallError::Unreachable(format!("{why:?}")))?;
        let heard = timeout(PATIENCE, connection.accept_uni())
            .await
            .map_err(|_| CallError::Late)?;
        let greeting = match heard {
            Ok(mut stream) => read(&connection, &mut stream).await?,
            Err(_) => return Err(closed(&connection)),
        };
        if greeting.answer != Answer::Ready {
            return Err(CallError::NotUnderstood);
        }
        Ok(Self {
            here: machine_of(endpoint),
            connection,
            there,
            nonce: greeting.next,
        })
    }

    pub async fn see(&mut self, signer: &impl OrderSigner) -> Result<Answer, CallError> {
        let text = signed_text(self.here, self.there, Action::See, &self.nonce);
        let signature = signer.sign(&text).ok_or(CallError::NotSigned)?;
        self.send(&Order {
            to: self.there,
            action: Action::See,
            nonce: self.nonce,
            signature: Base64Bytes(signature),
        })
        .await
    }

    pub async fn send(&mut self, order: &Order) -> Result<Answer, CallError> {
        let bytes = serde_json::to_vec(order).map_err(|_| CallError::NotUnderstood)?;
        let Ok((mut send, mut recv)) = self.connection.open_bi().await else {
            return Err(closed(&self.connection));
        };
        if send.write_all(&bytes).await.is_err() || send.finish().is_err() {
            return Err(closed(&self.connection));
        }
        let said = read(&self.connection, &mut recv).await?;
        self.nonce = said.next;
        Ok(said.answer)
    }

    pub const fn nonce(&self) -> Nonce {
        self.nonce
    }

    pub const fn connection(&self) -> &Connection {
        &self.connection
    }
}

async fn read(connection: &Connection, stream: &mut RecvStream) -> Result<Said, CallError> {
    let bytes = timeout(PATIENCE, stream.read_to_end(MAX_ANSWER_BYTES))
        .await
        .map_err(|_| CallError::Late)?
        .map_err(|_| closed(connection))?;
    serde_json::from_slice(&bytes).map_err(|_| CallError::NotUnderstood)
}

pub(super) fn closed(connection: &Connection) -> CallError {
    CallError::Closed(match connection.close_reason() {
        Some(iroh::endpoint::ConnectionError::ApplicationClosed(close)) => {
            u32::try_from(close.error_code.into_inner()).ok()
        }
        _ => None,
    })
}
