use std::future::Future;
use std::pin::pin;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::time::timeout;

use crate::confirm::{ConfirmKey, Role};
use crate::join::{
    Accepting, Card, Commitment, Committed, Failure, LASTS_SECONDS, Opening, Proof, Session, Side,
};
use crate::order::encoded;
use crate::peers::MachineId;
use crate::roster::{KeptCard, Keys, Roster, RosterError, Vouch};
use crate::starting_again::Again;

#[cfg(test)]
pub(crate) mod tests;

pub const MAX_MESSAGE_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinError {
    Exchange(Failure),
    List(RosterError),
    Cut,
    NotUnderstood,
    NoKey,
    NoOrderKey,
    NotAccepted,
    Moving,
}

impl From<Failure> for JoinError {
    fn from(why: Failure) -> Self {
        Self::Exchange(why)
    }
}

impl From<RosterError> for JoinError {
    fn from(why: RosterError) -> Self {
        Self::List(why)
    }
}

pub trait Wire {
    fn send(&mut self, message: Vec<u8>) -> impl Future<Output = Option<()>>;
    fn receive(&mut self) -> impl Future<Output = Option<Vec<u8>>>;
}

pub trait Person {
    fn type_the_other_number(&self, shown_here: &str) -> impl Future<Output = Option<String>>;
    fn vouch_for(&self, proof: &Proof) -> impl Future<Output = Option<Vouch>>;
    fn may_join(&self, _machine: MachineId) -> Result<(), JoinError> {
        Ok(())
    }
    fn accepts(&self) {}
    fn errand(&self) -> Option<u64> {
        None
    }
}

pub trait JoinKeys: Keys + Clone {
    fn make_confirm(&self, name: &str) -> impl Future<Output = Option<Option<ConfirmKey>>>;
    fn accept(&self, name: &str, joining: &Accepting) -> impl Future<Output = Option<Vec<u8>>>;
    fn keep_confirm(&self, name: &str) -> impl Future<Output = bool>;
    fn delete_confirm(&self, name: &str) -> bool;
    fn start_again(
        _list: &mut Roster<Self>,
        _again: Again,
        _is_free: &dyn Fn() -> bool,
    ) -> Result<(), RosterError> {
        Err(RosterError::NotThere)
    }
    #[must_use]
    fn asked_in(self, _errand: Option<u64>) -> Self {
        self
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Bytes(#[serde(with = "encoded")] Vec<u8>);

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Message {
    Commitment(Bytes),
    Opening(KeptCard),
    Accepted(Bytes),
}

pub struct Meeting<'a, P> {
    pub session: Session,
    pub side: Side,
    pub person: &'a P,
    pub now: &'a (dyn Fn() -> u64 + Sync),
}

struct Trying<'a, K: JoinKeys> {
    roster: &'a Mutex<Roster<K>>,
    name: String,
}

impl<K: JoinKeys> Drop for Trying<'_, K> {
    fn drop(&mut self) {
        let mut roster = held(self.roster);
        roster.gave_up(&self.name);
        let _ = delete_left_keys(&mut roster);
    }
}

fn held<K>(roster: &Mutex<Roster<K>>) -> MutexGuard<'_, Roster<K>> {
    roster.lock().unwrap_or_else(PoisonError::into_inner)
}

pub async fn join<K: JoinKeys, P: Person>(
    roster: &Mutex<Roster<K>>,
    wire: &mut impl Wire,
    meeting: &Meeting<'_, P>,
) -> Result<MachineId, JoinError> {
    let since = (meeting.now)();
    let trying = {
        let mut list = held(roster);
        list.can_join()?;
        list.count_a_try(since)?;
        let name = list.draw_a_name()?;
        Trying { roster, name }
    };
    let whole = Duration::from_secs(LASTS_SECONDS);
    let done = timeout(whole, exchange(&trying, wire, meeting, since)).await;
    done.unwrap_or(Err(Failure::Expired.into()))
}

pub fn delete_left_keys<K: JoinKeys>(roster: &mut Roster<K>) -> Result<(), RosterError> {
    roster.settle()?;
    for name in roster.keys_to_delete()? {
        if roster.keys().delete_confirm(&name) {
            roster.key_is_gone(&name)?;
        }
    }
    Ok(())
}

async fn exchange<K: JoinKeys, P: Person>(
    trying: &Trying<'_, K>,
    wire: &mut impl Wire,
    meeting: &Meeting<'_, P>,
    since: u64,
) -> Result<MachineId, JoinError> {
    let (now, name) = (meeting.now, trying.name.as_str());
    let (keys, role, has_bridges) = {
        let list = held(trying.roster);
        (list.keys().clone(), list.role(), list.has_bridges())
    };
    let keys = keys.asked_in(meeting.person.errand());
    let orders = keys.orders().map_err(|_| JoinError::NoKey)?;
    if role == Role::Controls && has_bridges && orders.is_none() {
        return Err(JoinError::NoOrderKey);
    }
    let confirms = keys.make_confirm(name).await.ok_or(JoinError::NoKey)?;
    let card = Card {
        identity: keys.identity(),
        orders: keys.orders().map_err(|_| JoinError::NoKey)?,
        confirms,
        role,
    };
    let (committed, ours) =
        Committed::start(meeting.session, meeting.side, card, keys.asks(), since)?;
    send(wire, &Message::Commitment(Bytes(ours.0.to_vec()))).await?;
    let Message::Commitment(Bytes(theirs)) = receive(wire).await? else {
        return Err(JoinError::NotUnderstood);
    };
    let theirs = theirs.try_into().map_err(|_| JoinError::NotUnderstood)?;
    let (opened, ours) = committed.receive(Commitment(theirs), now())?;
    send(wire, &Message::Opening(KeptCard::keep(&ours))).await?;
    let Message::Opening(theirs) = receive(wire).await? else {
        return Err(JoinError::NotUnderstood);
    };
    let theirs: Opening = theirs.read().ok_or(JoinError::NotUnderstood)?;
    let compared = opened.receive(theirs, now())?;
    held(trying.roster).may_add(compared.machine(), compared.role(), now())?;
    meeting.person.may_join(compared.machine())?;
    let accepts = async {
        let shown_here = compared.shown_here();
        let typed = meeting.person.type_the_other_number(&shown_here).await;
        let accepting = compared.typed(&typed.ok_or(JoinError::NotAccepted)?, now())?;
        let ours = keys.accept(name, &accepting).await;
        Ok(accepting.signed(ours.ok_or(JoinError::NotAccepted)?, now())?)
    };
    let (accepted, early) = while_both_are_there(wire, accepts).await?;
    meeting.person.accepts();
    send(
        wire,
        &Message::Accepted(Bytes(accepted.signature().to_vec())),
    )
    .await?;
    let theirs = match early {
        Some(early) => early,
        None => receive(wire).await?,
    };
    let Message::Accepted(Bytes(theirs)) = theirs else {
        return Err(JoinError::NotUnderstood);
    };
    let proof = accepted.receive(&theirs, now())?;
    let needs_a_vouch = held(trying.roster).needs_a_vouch(proof.machine(), now());
    let vouch = if needs_a_vouch {
        meeting.person.vouch_for(&proof).await
    } else {
        None
    };
    if !keys.keep_confirm(name).await {
        return Err(JoinError::NoKey);
    }
    let passed = now().checked_sub(since);
    if passed.is_none_or(|passed| passed >= LASTS_SECONDS) {
        return Err(Failure::Expired.into());
    }
    meeting.person.may_join(proof.machine())?;
    held(trying.roster).add(name, &proof, vouch, now())?;
    Ok(proof.machine())
}

async fn while_both_are_there<T>(
    wire: &mut impl Wire,
    work: impl Future<Output = Result<T, JoinError>>,
) -> Result<(T, Option<Message>), JoinError> {
    let mut work = pin!(work);
    let mut early = None;
    loop {
        tokio::select! {
            biased;
            done = &mut work => return Ok((done?, early)),
            said = receive(wire) => {
                let said = said?;
                early.get_or_insert(said);
            }
        }
    }
}

async fn send(wire: &mut impl Wire, message: &Message) -> Result<(), JoinError> {
    let bytes = serde_json::to_vec(message).map_err(|_| JoinError::NotUnderstood)?;
    wire.send(bytes).await.ok_or(JoinError::Cut)
}

async fn receive(wire: &mut impl Wire) -> Result<Message, JoinError> {
    let bytes = wire.receive().await.ok_or(JoinError::Cut)?;
    if bytes.len() > MAX_MESSAGE_BYTES {
        return Err(JoinError::NotUnderstood);
    }
    serde_json::from_slice(&bytes).map_err(|_| JoinError::NotUnderstood)
}
