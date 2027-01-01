use std::time::Duration;

use iroh::endpoint::{
    ConnectError, ConnectOptions, ConnectWithOptsError, ConnectingError, Connection, RecvStream,
};
use iroh::{Endpoint, EndpointAddr, RelayUrl};
use tokio::time::{Instant, sleep, timeout};

use super::frame::{Frame, MARK};
use super::{
    ALPN, Answer, Asked, LONGEST_ACTION, PATIENCE, PIECE_PATIENCE, WITHOUT_MARKS, is_direct_now,
    machine_of, machine_of_address, stays_in,
};
use crate::about_you::{Stamp, Told};
use crate::called::Called;
use crate::confirm::{Allows, Confirmation, Pass};
use crate::crossing::ledger::CrossingId;
use crate::crossing::parcel::PIECE;
use crate::forgetting::{Notice, ToDeliver};
use crate::hands::{Followed, MAX_ANSWER_BYTES, Outcome, Why};
use crate::marks::{Holds, Mark, NextMark, Took};
use crate::members::Transcript;
use crate::order::{Action, Base64Bytes, MAX_ORDER_BYTES, Nonce, Order, OrderSignature};
use crate::peers::MachineId;
use crate::photo::{BYTES, Photo};
use crate::signing::{Confirmer, NoYes, OrderSigner, ToConfirm, Unsigned, UnsignedPass};
use crate::told_names::ToldName;
use crate::vouching::{Landed, Of, Petitions, Verdict};

const LONGEST_CONFIRMATION: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallError {
    ForeignRelay,
    Late,
    Unreachable,
    Distrusted,
    Closed(Option<u32>),
    NotSigned,
    NotConfirmed,
    BoxFailed,
    TooBig,
    NotUnderstood,
    NotTheSame,
    Forgotten,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoPiece {
    Line(CallError),
    Refused(Why),
}

impl From<CallError> for NoPiece {
    fn from(why: CallError) -> Self {
        Self::Line(why)
    }
}

const fn without_a_yes(why: NoYes) -> CallError {
    match why {
        NoYes::SaidNo => CallError::NotConfirmed,
        NoYes::Failed => CallError::BoxFailed,
    }
}

const DIRECT_PATIENCE: Duration = Duration::from_secs(3);
const DIRECT_LOOK: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug)]
pub struct ShownOut {
    pub signature: OrderSignature,
    pub by: Option<MachineId>,
}

pub struct Caller {
    connection: Connection,
    here: MachineId,
    there: MachineId,
    shown_out: Option<ShownOut>,
}

impl Caller {
    pub async fn dial(
        endpoint: &Endpoint,
        address: EndpointAddr,
        relays: &[RelayUrl],
    ) -> Result<Self, CallError> {
        let caller = Self::knock(endpoint, address, relays).await?;
        match caller.shown_out {
            None => Ok(caller),
            Some(_) => Err(CallError::Forgotten),
        }
    }

    pub async fn knock(
        endpoint: &Endpoint,
        address: EndpointAddr,
        relays: &[RelayUrl],
    ) -> Result<Self, CallError> {
        if !stays_in(relays, &address) {
            return Err(CallError::ForeignRelay);
        }
        let there = machine_of_address(&address);
        let connection = timeout(PATIENCE, connected(endpoint, address))
            .await
            .map_err(|_| CallError::Late)?
            .map_err(|why| why_not(&why))?;
        let heard = timeout(PATIENCE, connection.accept_uni())
            .await
            .map_err(|_| CallError::Late)?;
        let greeting = match heard {
            Ok(mut stream) => read(&connection, &mut stream, PATIENCE).await?,
            Err(_) => return Err(closed(&connection)),
        };
        let here = machine_of(endpoint);
        let shown_out = match greeting {
            Answer::Ready => None,
            Answer::ShownOut { signature, by } => Some(ShownOut { signature, by }),
            _ => return Err(CallError::NotUnderstood),
        };
        Ok(Self {
            here,
            shown_out,
            connection,
            there,
        })
    }

    pub async fn meet(
        endpoint: &Endpoint,
        address: EndpointAddr,
        relays: &[RelayUrl],
        ours: Transcript,
    ) -> Result<Self, CallError> {
        let caller = Self::dial(endpoint, address, relays).await?;
        caller.is_the_same(ours).await?;
        Ok(caller)
    }

    pub async fn is_the_same(&self, ours: Transcript) -> Result<(), CallError> {
        self.is_the_same_marked(ours, None).await
    }

    pub async fn is_the_same_marked(
        &self,
        ours: Transcript,
        mark: Option<Mark>,
    ) -> Result<(), CallError> {
        let same = Base64Bytes(ours);
        let asked = match mark.filter(|_| self.knows_marks()) {
            Some(mark) => Asked::SameBridgeMarked {
                exchange: same,
                mark,
            },
            None => Asked::SameBridge(same),
        };
        match self.ask(&asked).await? {
            Answer::SameBridge(theirs) if theirs == same => Ok(()),
            _ => Err(CallError::NotTheSame),
        }
    }

    pub fn knows_marks(&self) -> bool {
        self.connection.alpn() == ALPN
    }

    pub async fn mark(&self) -> Result<Holds, CallError> {
        match self.ask(&Asked::Mark).await? {
            Answer::Holds(holds) => Ok(holds),
            _ => Err(CallError::NotUnderstood),
        }
    }

    pub async fn give_mark(&self, next: NextMark) -> Result<Took, CallError> {
        match self.ask(&Asked::TakeMark(next)).await? {
            Answer::Took(took) => Ok(took),
            _ => Err(CallError::NotUnderstood),
        }
    }

    pub async fn who_are_you(&self) -> Result<Called, CallError> {
        match self.ask(&Asked::WhoAreYou).await? {
            Answer::IAm(called) => Ok(called.as_told()),
            _ => Err(CallError::NotUnderstood),
        }
    }

    pub async fn about_you(&self) -> Result<Told, CallError> {
        match self.ask(&Asked::AboutYou).await? {
            Answer::AboutYou(told) => Ok(told),
            _ => Err(CallError::NotUnderstood),
        }
    }

    pub async fn your_names(&self) -> Result<Vec<ToldName>, CallError> {
        match self.ask(&Asked::YourNames).await? {
            Answer::YourNames(names) => Ok(names),
            _ => Err(CallError::NotUnderstood),
        }
    }

    pub async fn petitions(&self) -> Result<Petitions, CallError> {
        match self.ask(&Asked::Petitions).await? {
            Answer::Petitions(all) => Ok(all),
            _ => Err(CallError::NotUnderstood),
        }
    }

    pub async fn vouch(&self, of: Of, says: Verdict) -> Result<Landed, CallError> {
        match self.ask(&Asked::Vouch { of, says }).await? {
            Answer::Vouched(landed) => Ok(landed),
            _ => Err(CallError::NotUnderstood),
        }
    }

    pub async fn photo_of_you(&self, stamp: Stamp) -> Result<Photo, CallError> {
        let words = serde_json::to_vec(&Asked::PhotoOfYou(stamp));
        let words = words.map_err(|_| CallError::NotUnderstood)?;
        let bytes = self.exchange(&[&words], BYTES + 1).await?;
        let pixels = bytes.strip_prefix(&[MARK]).map(<[u8]>::to_vec);
        pixels.and_then(Photo::of).ok_or(CallError::NotUnderstood)
    }

    pub async fn is_direct(&self) -> bool {
        let until = Instant::now() + DIRECT_PATIENCE;
        while !is_direct_now(&self.connection) {
            if Instant::now() >= until || self.connection.close_reason().is_some() {
                return false;
            }
            sleep(DIRECT_LOOK).await;
        }
        true
    }

    pub const fn shown_out(&self) -> Option<ShownOut> {
        self.shown_out
    }

    pub async fn see(&self, signer: &impl OrderSigner) -> Result<Answer, CallError> {
        self.act(signer, Action::See, "").await
    }

    pub async fn act(
        &self,
        signer: &impl OrderSigner,
        action: Action,
        data: &str,
    ) -> Result<Answer, CallError> {
        let order = self.ordered(signer, action, data).await?;
        self.send(&order).await
    }

    pub async fn ordered(
        &self,
        signer: &impl OrderSigner,
        action: Action,
        data: &str,
    ) -> Result<Order, CallError> {
        self.fits(action, data)?;
        let nonce = self.number().await?;
        signed(signer, self.unsigned(action, data, nonce)).await
    }

    pub async fn act_confirmed(
        &self,
        signer: &impl OrderSigner,
        confirmer: &impl Confirmer,
        action: Action,
        data: &str,
    ) -> Result<Answer, CallError> {
        let order = self.confirmed(signer, confirmer, action, data).await?;
        self.send(&order).await
    }

    pub async fn confirmed(
        &self,
        signer: &impl OrderSigner,
        confirmer: &impl Confirmer,
        action: Action,
        data: &str,
    ) -> Result<Order, CallError> {
        self.fits(action, data)?;
        let nonce = self.number().await?;
        let order = self.unsigned(action, data, nonce);
        let confirmation = confirmer.confirm(&ToConfirm::Order(order.clone())).await;
        let confirmation = confirmation.map_err(without_a_yes)?;
        let mut order = signed(signer, order).await?;
        order.confirmation = Some(Confirmation(confirmation));
        Ok(order)
    }

    pub async fn day_pass(
        &self,
        confirmer: &impl Confirmer,
        allows: Allows,
    ) -> Result<Answer, CallError> {
        let nonce = self.number().await?;
        let pass = ToConfirm::Pass(UnsignedPass {
            from: self.here,
            to: self.there,
            allows,
            nonce,
        });
        let signature = confirmer.confirm(&pass).await;
        let signature = signature.map_err(without_a_yes)?;
        self.ask(&Asked::Pass(Pass {
            to: self.there,
            allows,
            nonce,
            signature: Confirmation(signature),
        }))
        .await
    }

    fn fits(&self, action: Action, data: &str) -> Result<(), CallError> {
        let longest = Asked::Order(Order {
            to: self.there,
            action,
            data: data.to_owned(),
            nonce: Base64Bytes([0; 32]),
            signature: Base64Bytes([0; 64]),
            confirmation: Some(Confirmation(vec![0; LONGEST_CONFIRMATION])),
        });
        let bytes = serde_json::to_vec(&longest).map_err(|_| CallError::NotUnderstood)?;
        if bytes.len() > MAX_ORDER_BYTES {
            return Err(CallError::TooBig);
        }
        Ok(())
    }

    fn unsigned(&self, action: Action, data: &str, nonce: Nonce) -> Unsigned {
        Unsigned {
            from: self.here,
            to: self.there,
            action,
            data: data.to_owned(),
            nonce,
        }
    }

    pub async fn number(&self) -> Result<Nonce, CallError> {
        match self.ask(&Asked::Number).await? {
            Answer::Number(nonce) => Ok(nonce),
            _ => Err(CallError::NotUnderstood),
        }
    }

    pub async fn tell(&self, notices: Vec<Notice>) -> Result<Vec<Notice>, CallError> {
        match self.ask(&Asked::Forgot(notices)).await? {
            Answer::Forgot(theirs) => Ok(theirs),
            _ => Err(CallError::NotUnderstood),
        }
    }

    pub async fn deliver(&self, order: ToDeliver) -> Result<(), CallError> {
        match self.ask(&Asked::Stand(order)).await? {
            Answer::Stood => Ok(()),
            _ => Err(CallError::NotUnderstood),
        }
    }

    pub async fn send(&self, order: &Order) -> Result<Answer, CallError> {
        self.ask(&Asked::Order(order.clone())).await
    }

    async fn ask(&self, asked: &Asked) -> Result<Answer, CallError> {
        let bytes = serde_json::to_vec(asked).map_err(|_| CallError::NotUnderstood)?;
        let Ok((mut send, mut recv)) = self.connection.open_bi().await else {
            return Err(closed(&self.connection));
        };
        if send.write_all(&bytes).await.is_err() || send.finish().is_err() {
            return Err(closed(&self.connection));
        }
        let patience = match asked {
            Asked::Number
            | Asked::Pass(_)
            | Asked::Piece { .. }
            | Asked::SameBridge(_)
            | Asked::SameBridgeMarked { .. }
            | Asked::Mark
            | Asked::TakeMark(_)
            | Asked::Stand(_)
            | Asked::WhoAreYou
            | Asked::AboutYou
            | Asked::YourNames
            | Asked::PhotoOfYou(_)
            | Asked::Petitions
            | Asked::Vouch { .. } => PATIENCE,
            Asked::Order(_) | Asked::Forgot(_) => LONGEST_ACTION,
        };
        read(&self.connection, &mut recv, patience).await
    }

    pub async fn piece(&self, crossing: &CrossingId, at: u64) -> Result<Vec<u8>, NoPiece> {
        let asked = Asked::Piece {
            crossing: crossing.clone(),
            at,
        };
        let words = serde_json::to_vec(&asked).map_err(|_| CallError::NotUnderstood)?;
        let bytes = self.exchange(&[&words], PIECE + 1).await?;
        match bytes.split_first() {
            Some((&MARK, piece)) if !piece.is_empty() => Ok(piece.to_vec()),
            _ => Err(refusal(&bytes)),
        }
    }

    pub async fn give_piece(
        &self,
        crossing: &CrossingId,
        at: u64,
        piece: &[u8],
    ) -> Result<u64, NoPiece> {
        let head = Frame::head(crossing, at);
        let bytes = self.exchange(&[&head, piece], MAX_ANSWER_BYTES).await?;
        match serde_json::from_slice(&bytes) {
            Ok(Answer::Outcome(Outcome::Followed(Followed::Have(have)))) => Ok(have),
            _ => Err(refusal(&bytes)),
        }
    }

    async fn exchange(&self, parts: &[&[u8]], longest: usize) -> Result<Vec<u8>, CallError> {
        let talk = async {
            let (mut send, mut recv) = self.connection.open_bi().await.ok()?;
            let mut is_heard = true;
            for part in parts {
                is_heard = is_heard && send.write_all(part).await.is_ok();
            }
            if is_heard {
                send.finish().ok()?;
            }
            recv.read_to_end(longest).await.ok()
        };
        timeout(PIECE_PATIENCE, talk)
            .await
            .map_err(|_| CallError::Late)?
            .ok_or_else(|| closed(&self.connection))
    }

    pub const fn there(&self) -> MachineId {
        self.there
    }

    pub const fn connection(&self) -> &Connection {
        &self.connection
    }
}

async fn connected(endpoint: &Endpoint, address: EndpointAddr) -> Result<Connection, ConnectError> {
    let also = ConnectOptions::new().with_additional_alpns(vec![WITHOUT_MARKS.to_vec()]);
    let connecting = endpoint.connect_with_opts(address, ALPN, also).await?;
    Ok(connecting.await?)
}

fn refusal(bytes: &[u8]) -> NoPiece {
    match serde_json::from_slice(bytes) {
        Ok(Answer::Outcome(Outcome::NotDone(why))) => NoPiece::Refused(why),
        _ => NoPiece::Line(CallError::NotUnderstood),
    }
}

async fn read(
    connection: &Connection,
    stream: &mut RecvStream,
    patience: Duration,
) -> Result<Answer, CallError> {
    let bytes = timeout(patience, stream.read_to_end(MAX_ANSWER_BYTES))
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

const fn why_not(why: &ConnectError) -> CallError {
    match why {
        ConnectError::Connect {
            source: ConnectWithOptsError::LocallyRejected { .. },
            ..
        }
        | ConnectError::Connecting {
            source: ConnectingError::LocallyRejected { .. },
            ..
        } => CallError::Distrusted,
        _ => CallError::Unreachable,
    }
}

async fn signed(signer: &impl OrderSigner, order: Unsigned) -> Result<Order, CallError> {
    let signature = signer.sign(&order).await.ok_or(CallError::NotSigned)?;
    Ok(Order {
        to: order.to,
        action: order.action,
        data: order.data,
        nonce: order.nonce,
        signature: Base64Bytes(signature),
        confirmation: None,
    })
}
