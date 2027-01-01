use iroh::{Endpoint, EndpointAddr, RelayUrl};
use tokio::sync::Mutex;

use super::caller::{CallError, Caller, NoPiece};
use super::{Answer, NOT_AN_ORDER, machine_of_address};
use crate::confirm::{Need, Role};
use crate::crossing::ledger::CrossingId;
use crate::hands::{Cancelled, Far, Following, Looking, Lost, Moving, Orders, Outcome, Why};
use crate::order::{Action, Order};
use crate::peers::MachineId;
use crate::roads::{Bridged, Bridges};
use crate::signing::{Confirmer, OrderSigner};

pub struct Road<S, C> {
    endpoint: Endpoint,
    address: EndpointAddr,
    relays: Vec<RelayUrl>,
    there: Role,
    signer: S,
    confirmer: C,
    bridge: Option<(Bridges, Bridged)>,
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
            bridge: None,
            line: Mutex::default(),
        }
    }

    pub fn of_bridge(mut self, bridges: Bridges, bridged: Bridged) -> Self {
        self.bridge = Some((bridges, bridged));
        self
    }

    async fn while_bridged<T>(&self, work: impl Future<Output = T> + Send) -> Result<T, Lost> {
        let Some((bridges, bridged)) = &self.bridge else {
            return Ok(work.await);
        };
        let there = machine_of_address(&self.address);
        tokio::select! {
            biased;
            () = bridges.gone(there, bridged.exchange) => Err(if bridges.is_closed() || bridges.marks().is_stopped(there) {
                Lost::Line
            } else {
                Lost::Forgotten
            }),
            done = work => Ok(done),
        }
    }

    async fn dialled<'a>(&self, line: &'a mut Option<Caller>) -> Result<&'a Caller, Lost> {
        if let (Some(open), Some((bridges, bridged))) = (&line, &self.bridge)
            && bridges.marks().is_due(open.there())
            && bridges.check(open, bridged).await.is_err()
        {
            hang_up(line);
        }
        if line.is_none() {
            let (endpoint, address) = (&self.endpoint, self.address.clone());
            let caller = match &self.bridge {
                Some((bridges, bridged)) => {
                    bridges.meet(endpoint, address, &self.relays, bridged).await
                }
                None => Caller::dial(endpoint, address, &self.relays).await,
            };
            if let (Err(CallError::Forgotten), Some((bridges, _))) = (&caller, &self.bridge) {
                bridges.shut_us_out(machine_of_address(&self.address));
            }
            *line = Some(caller.map_err(|why| match why {
                CallError::NotTheSame => Lost::JoinAgain,
                CallError::Forgotten => Lost::Forgotten,
                _ => Lost::Line,
            })?);
        }
        line.as_ref().ok_or(Lost::Line)
    }

    async fn asks_who_is_there(&self, line: &mut Option<Caller>) -> Result<Answer, Lost> {
        let caller = self.dialled(line).await;
        let caller = caller.map_err(unsent)?;
        let answer = caller.act(&self.signer, Action::Agents, "").await;
        answer.map_err(|why| never_sent(line, why))
    }

    async fn with_pass(&self, line: &mut Option<Caller>) -> Result<Option<Answer>, Lost> {
        let answer = self.asks_who_is_there(line).await?;
        if answer != Answer::NeedsPass {
            return Ok(Some(answer));
        }
        let caller = self.dialled(line).await.map_err(unsent)?;
        let passed = caller.day_pass(&self.confirmer, self.there.pass()).await;
        match passed {
            Ok(Answer::PassTaken) => Ok(None),
            Ok(_) => Err(Lost::NotConfirmed),
            Err(why) => Err(never_sent(line, why)),
        }
    }
}

impl<S: OrderSigner + Send + Sync, C: Confirmer + Send + Sync> Road<S, C> {
    async fn agents(&self, line: &mut Option<Caller>) -> Result<Outcome, Lost> {
        let answer = match self.with_pass(line).await? {
            Some(answer) => answer,
            None => self.asks_who_is_there(line).await?,
        };
        heard(line, Ok(answer))
    }

    async fn ready(
        &self,
        line: &mut Option<Caller>,
        action: Action,
        data: &str,
        is_cancelled: Cancelled<'_>,
    ) -> Result<Order, Lost> {
        let need = self.there.needs(action);
        if need == Need::DayPass {
            self.with_pass(line).await?;
        }
        if is_cancelled() {
            return Err(Lost::NeverSent);
        }
        let caller = self.dialled(line).await.map_err(unsent)?;
        let order = if need == Need::EachTime {
            let (signer, confirmer) = (&self.signer, &self.confirmer);
            caller.confirmed(signer, confirmer, action, data).await
        } else {
            caller.ordered(&self.signer, action, data).await
        };
        let order = order.map_err(|why| never_sent(line, why))?;
        if is_cancelled() {
            return Err(Lost::NeverSent);
        }
        Ok(order)
    }

    async fn follows(&self, line: &mut Option<Caller>, data: &str) -> Result<Outcome, Lost> {
        let caller = self.dialled(line).await.map_err(|_| Lost::Line)?;
        let answer = caller.act(&self.signer, Action::Follow, data).await;
        heard(line, answer)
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
        if action == Action::Agents {
            let agents = self.while_bridged(self.agents(&mut line)).await;
            return unless_forgotten(&mut line, agents.map_err(unsent))?;
        }
        let ready = self.ready(&mut line, action, data, is_cancelled);
        let ready = self.while_bridged(ready).await;
        let order = unless_forgotten(&mut line, ready.map_err(unsent))??;
        let caller = line.as_ref().ok_or(Lost::NeverSent)?;
        match self.while_bridged(caller.send(&order)).await {
            Ok(Err(CallError::Closed(Some(NOT_AN_ORDER)))) if action == Action::Code => {
                hang_up(&mut line);
                Ok(Outcome::NotDone(Why::OlderThere))
            }
            Ok(answer) => heard(&mut line, answer),
            Err(_) => {
                hang_up(&mut line);
                Err(Lost::Line)
            }
        }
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
        let followed = self.while_bridged(self.follows(&mut line, &data)).await;
        unless_forgotten(&mut line, followed)?
    }

    async fn look(&self, looking: &Looking, is_cancelled: Cancelled<'_>) -> Result<Outcome, Lost> {
        let data = serde_json::to_string(looking).map_err(|_| Lost::NeverSent)?;
        self.order(Action::Code, &data, is_cancelled).await
    }

    async fn piece(&self, crossing: &CrossingId, at: u64) -> Result<Result<Vec<u8>, Why>, Lost> {
        let mut line = self.line.lock().await;
        let piece = async {
            let caller = self.dialled(&mut line).await.map_err(halfway)?;
            Ok(caller.piece(crossing, at).await)
        };
        let piece = self.while_bridged(piece).await;
        let piece = unless_forgotten(&mut line, piece)??;
        carried(&mut line, piece)
    }

    async fn give_piece(
        &self,
        crossing: &CrossingId,
        at: u64,
        piece: &[u8],
    ) -> Result<Result<u64, Why>, Lost> {
        let mut line = self.line.lock().await;
        let kept = async {
            let caller = self.dialled(&mut line).await.map_err(halfway)?;
            let most = super::most_in_a_piece(caller.connection());
            let piece = piece.get(..most).unwrap_or(piece);
            Ok(caller.give_piece(crossing, at, piece).await)
        };
        let kept = self.while_bridged(kept).await;
        let kept = unless_forgotten(&mut line, kept)??;
        carried(&mut line, kept)
    }

    async fn is_direct(&self) -> Result<bool, Lost> {
        let mut line = self.line.lock().await;
        let looked = async {
            for _ in 0..2 {
                let caller = self.dialled(&mut line).await?;
                let is_direct = caller.is_direct().await;
                if caller.connection().close_reason().is_none() {
                    return Ok(is_direct);
                }
                hang_up(&mut line);
            }
            Err(Lost::Line)
        };
        let looked = self.while_bridged(looked).await;
        unless_forgotten(&mut line, looked)?
    }
}

fn unless_forgotten<T>(line: &mut Option<Caller>, done: Result<T, Lost>) -> Result<T, Lost> {
    if done.is_err() {
        hang_up(line);
    }
    done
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
    match why {
        CallError::NotConfirmed => return Lost::NotConfirmed,
        CallError::BoxFailed => return Lost::BoxFailed,
        _ => {}
    }
    hang_up(line);
    Lost::NeverSent
}

const fn halfway(why: Lost) -> Lost {
    match why {
        Lost::Forgotten => Lost::Line,
        _ => why,
    }
}

const fn unsent(why: Lost) -> Lost {
    match why {
        Lost::JoinAgain | Lost::Forgotten => why,
        _ => Lost::NeverSent,
    }
}

fn hang_up(line: &mut Option<Caller>) {
    if let Some(caller) = line.take() {
        caller.connection().close(0u32.into(), b"again");
    }
}
