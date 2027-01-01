use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, oneshot};

use crate::join::Proof;
use crate::order::{Base64Bytes, encoded};
use crate::peers::MachineId;
use crate::roster::{KeptProof, Vouch};

pub mod giving;
pub mod going;
#[cfg(test)]
mod tests;
mod tries;

const MOST_ANSWERED: usize = 8;

pub type Of = Base64Bytes<32>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VouchAsked {
    pub request: u64,
    pub on: MachineId,
    pub seconds_left: u64,
    pub joins: Option<MachineId>,
    pub answered: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NotVouched {
    SaidNo,
    WrongNumber,
    TooManyTries,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    Yes(Signature),
    No(NotVouched),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Signature(#[serde(with = "encoded")] pub Vec<u8>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Landed {
    Taken,
    Elsewhere,
    NotThere,
    Refused,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Petition {
    pub of: Of,
    pub proof: Box<KeptProof>,
    pub seconds_left: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Answered {
    pub of: Of,
    pub seconds_left: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Petitions {
    pub open: Option<Petition>,
    pub answered: Vec<Answered>,
    pub leave_with_you: BTreeSet<MachineId>,
}

struct Said {
    by: MachineId,
    verdict: Verdict,
    lands: oneshot::Sender<Landed>,
}

struct Open {
    of: Of,
    proof: Box<KeptProof>,
    until: u64,
    may: BTreeSet<MachineId>,
    cannot: BTreeSet<MachineId>,
    says: mpsc::UnboundedSender<Said>,
}

struct Over {
    of: Of,
    until: u64,
    by: MachineId,
}

#[derive(Default)]
struct State {
    open: Option<Open>,
    over: Vec<Over>,
}

#[derive(Clone, Default)]
pub struct Doorbell(Arc<Mutex<State>>);

pub struct Ringing {
    bell: Doorbell,
    of: Of,
    until: u64,
    heard: mpsc::UnboundedReceiver<Said>,
    weighed: Option<(MachineId, oneshot::Sender<Landed>)>,
}

impl Doorbell {
    pub fn ring(&self, proof: &Proof, may: BTreeSet<MachineId>, until: u64) -> Option<Ringing> {
        let of = Base64Bytes(proof.transcript().ok()?);
        let (says, heard) = mpsc::unbounded_channel();
        self.held().open = Some(Open {
            of,
            proof: Box::new(KeptProof::keep(proof)),
            until,
            may,
            cannot: BTreeSet::new(),
            says,
        });
        Some(Ringing {
            bell: self.clone(),
            of,
            until,
            heard,
            weighed: None,
        })
    }

    pub fn seen_by(&self, machine: MachineId, now: u64) -> Petitions {
        let mut state = self.held();
        state.over.retain(|it| it.until > now);
        let open = state.open.as_ref();
        let open = open.filter(|it| it.until > now && it.is_for(machine));
        let elsewhere = state.over.iter().filter(|it| it.by != machine);
        Petitions {
            open: open.map(|it| Petition {
                of: it.of,
                proof: it.proof.clone(),
                seconds_left: it.until - now,
            }),
            answered: elsewhere
                .map(|it| Answered {
                    of: it.of,
                    seconds_left: it.until - now,
                })
                .collect(),
            leave_with_you: BTreeSet::new(),
        }
    }

    pub async fn hear(&self, by: MachineId, of: Of, verdict: Verdict, now: u64) -> Landed {
        let (lands, landed) = oneshot::channel();
        {
            let mut state = self.held();
            let open = state.open.as_mut();
            let Some(open) = open.filter(|it| it.of == of && it.until > now) else {
                return state.how_it_ended(by, of);
            };
            if !open.may.contains(&by) {
                return Landed::NotThere;
            }
            if verdict == Verdict::No(NotVouched::TooManyTries) {
                open.cannot.insert(by);
                if !open.may.is_subset(&open.cannot) {
                    return Landed::Taken;
                }
            }
            drop(open.says.send(Said { by, verdict, lands }));
        }
        if let Ok(landed) = landed.await {
            return landed;
        }
        match self.held().how_it_ended(by, of) {
            Landed::NotThere => Landed::Refused,
            ended => ended,
        }
    }

    fn held(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Open {
    fn is_for(&self, machine: MachineId) -> bool {
        self.may.contains(&machine) && !self.cannot.contains(&machine)
    }
}

impl State {
    fn how_it_ended(&self, by: MachineId, of: Of) -> Landed {
        let over = self.over.iter().find(|it| it.of == of);
        over.map_or(Landed::NotThere, |it| {
            if it.by == by {
                Landed::Taken
            } else {
                Landed::Elsewhere
            }
        })
    }
}

impl Ringing {
    pub async fn answer(&mut self) -> Result<Vouch, NotVouched> {
        if let Some((_, lands)) = self.weighed.take() {
            let _ = lands.send(Landed::Refused);
        }
        let said = self.heard.recv().await.ok_or(NotVouched::Failed)?;
        let Said { by, verdict, lands } = said;
        self.weighed = Some((by, lands));
        match verdict {
            Verdict::Yes(Signature(signature)) => Ok(Vouch { by, signature }),
            Verdict::No(why) => {
                self.is_answered();
                Err(why)
            }
        }
    }

    pub fn is_answered(&mut self) {
        let Some((by, lands)) = self.weighed.take() else {
            return;
        };
        let mut state = self.bell.held();
        state.open.take_if(|it| it.of == self.of);
        if state.over.len() >= MOST_ANSWERED {
            state.over.remove(0);
        }
        state.over.push(Over {
            of: self.of,
            until: self.until,
            by,
        });
        drop(state);
        self.heard.close();
        while self.heard.try_recv().is_ok() {}
        let _ = lands.send(Landed::Taken);
    }
}

impl Drop for Ringing {
    fn drop(&mut self) {
        self.bell.held().open.take_if(|it| it.of == self.of);
    }
}
