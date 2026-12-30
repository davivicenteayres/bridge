use iroh::{Endpoint, EndpointAddr, RelayUrl};
use tokio::sync::Mutex;

use super::caller::{CallError, Caller, NoPiece};
use super::{Answer, machine_of_address};
use crate::confirm::{Need, Role};
use crate::crossing::ledger::CrossingId;
use crate::hands::{Cancelled, Far, Following, Lost, Moving, Orders, Outcome, Why};
use crate::members::Transcript;
use crate::order::Action;
use crate::peers::MachineId;
use crate::signing::{Confirmer, OrderSigner};

pub struct Road<S, C> {
    endpoint: Endpoint,
    address: EndpointAddr,
    relays: Vec<RelayUrl>,
    there: Role,
    signer: S,
    confirmer: C,
    exchange: Option<Transcript>,
    line: Mutex<Option<Caller>>,
}

impl<S: OrderSigner + Send + Sync, C: Confirmer + Send + Sync> Road<S, C> {
    pub fn new(
        endpoint: Endpoint,
        address: EndpointAddr,
        relays: Vec<RelayUrl>,
        there: Role,
        signer: S,
        confirmer: C,
    ) -> Self {
        Self {
            endpoint,
            address,
            relays,
            there,
            signer,
            confirmer,
            exchange: None,
            line: Mutex::default(),
        }
    }

    pub fn of_exchange(mut self, exchange: Transcript) -> Self {
        self.exchange = Some(exchange);
        self
    }

    async fn dialled<'a>(&self, line: &'a mut Option<Caller>) -> Result<&'a Caller, Lost> {
        if line.is_none() {
            let (endpoint, address) = (&self.endpoint, self.address.clone());
            let caller = match self.exchange {
                Some(ours) => Caller::meet(endpoint, address, &self.relays, ours).await,
                None => Caller::dial(endpoint, address, &self.relays).await,
            };
            *line = Some(caller.map_err(|_| Lost::Line)?);
        }
        line.as_ref().ok_or(Lost::Line)
    }

    async fn look(&self, line: &mut Option<Caller>) -> Result<Answer, Lost> {
        let caller = self.dialled(line).await;
        let caller = caller.map_err(|_| Lost::NeverSent)?;
        let answer = caller.act(&self.signer, Action::Agents, "").await;
        answer.map_err(|why| never_sent(line, why))
    }

    async fn with_pass(&self, line: &mut Option<Caller>) -> Result<Option<Answer>, Lost> {
        let answer = self.look(line).await?;
        if answer != Answer::NeedsPass {
            return Ok(Some(answer));
        }
        let caller = self.dialled(line).await.map_err(|_| Lost::NeverSent)?;
        let passed = caller.day_pass(&self.confirmer, self.there.pass()).await;
        match passed {
            Ok(Answer::PassTaken) => Ok(None),
            Ok(_) => Err(Lost::NotConfirmed),
            Err(why) => Err(never_sent(line, why)),
        }
    }
}

impl<S: OrderSigner + Send + Sync, C: Confirmer + Send + Sync> Orders for Road<S, C> {
    async fn order(
        &self,
        action: Action,
        data: &str,
        is_cancelled: Cancelled<'_>,
    ) -> Result<Outcome, Lost> {
        let mut line = self.line.lock().await;
        let need = self.there.needs(action);
        if need == Need::DayPass && action != Action::Agents {
            self.with_pass(&mut line).await?;
        }
        if is_cancelled() {
            return Err(Lost::NeverSent);
        }
        if action == Action::Agents {
            return match self.with_pass(&mut line).await? {
                Some(answer) => heard(&mut line, Ok(answer)),
                None => self
                    .look(&mut line)
                    .await
                    .and_then(|answer| heard(&mut line, Ok(answer))),
            };
        }
        let caller = self.dialled(&mut line).await;
        let caller = caller.map_err(|_| Lost::NeverSent)?;
        let order = if need == Need::EachTime {
            let (signer, confirmer) = (&self.signer, &self.confirmer);
            caller.confirmed(signer, confirmer, action, data).await
        } else {
            caller.ordered(&self.signer, action, data).await
        };
        let order = match order {
            Ok(order) => order,
            Err(why) => return Err(never_sent(&mut line, why)),
        };
        if is_cancelled() {
            return Err(Lost::NeverSent);
        }
        let answer = caller.send(&order).await;
        heard(&mut line, answer)
    }
}

impl<S: OrderSigner + Send + Sync, C: Confirmer + Send + Sync> Far for Road<S, C> {
    fn machine(&self) -> MachineId {
        machine_of_address(&self.address)
    }

    async fn begin(&self, moving: &Moving, is_cancelled: Cancelled<'_>) -> Result<Outcome, Lost> {
        let data = serde_json::to_string(moving).map_err(|_| Lost::NeverSent)?;
        self.order(Action::Move, &data, is_cancelled).await
    }

    async fn follow(&self, following: &Following) -> Result<Outcome, Lost> {
        let data = serde_json::to_string(following).map_err(|_| Lost::Line)?;
        let mut line = self.line.lock().await;
        let caller = self.dialled(&mut line).await?;
        let answer = caller.act(&self.signer, Action::Follow, &data).await;
        heard(&mut line, answer)
    }

    async fn piece(&self, crossing: &CrossingId, at: u64) -> Result<Result<Vec<u8>, Why>, Lost> {
        let mut line = self.line.lock().await;
        let caller = self.dialled(&mut line).await?;
        let piece = caller.piece(crossing, at).await;
        carried(&mut line, piece)
    }

    async fn give_piece(
        &self,
        crossing: &CrossingId,
        at: u64,
        piece: &[u8],
    ) -> Result<Result<u64, Why>, Lost> {
        let mut line = self.line.lock().await;
        let caller = self.dialled(&mut line).await?;
        let kept = caller.give_piece(crossing, at, piece).await;
        carried(&mut line, kept)
    }
}

fn heard(line: &mut Option<Caller>, answer: Result<Answer, CallError>) -> Result<Outcome, Lost> {
    match answer {
        Ok(Answer::Outcome(outcome)) => Ok(outcome),

        Ok(Answer::NeedsConfirmation | Answer::NeedsPass) => Err(Lost::NotConfirmed),
        Ok(Answer::Refused | Answer::Expired) => Ok(Outcome::NotDone(Why::OrderRefused)),
        _ => {
            hang_up(line);
            Err(Lost::Line)
        }
    }
}

fn carried<T>(line: &mut Option<Caller>, told: Result<T, NoPiece>) -> Result<Result<T, Why>, Lost> {
    match told {
        Ok(told) => Ok(Ok(told)),
        Err(NoPiece::Refused(why)) => Ok(Err(why)),
        Err(NoPiece::Line(_)) => {
            hang_up(line);
            Err(Lost::Line)
        }
    }
}

fn never_sent(line: &mut Option<Caller>, why: CallError) -> Lost {
    if why == CallError::NotConfirmed {
        return Lost::NotConfirmed;
    }
    hang_up(line);
    Lost::NeverSent
}

fn hang_up(line: &mut Option<Caller>) {
    if let Some(caller) = line.take() {
        caller.connection().close(0u32.into(), b"again");
    }
}
