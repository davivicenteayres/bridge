use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;

use super::moving::{
    Arrival, Followed, Following, Giving, Leaving, Moving, now, random_crossing, refused,
};
use super::receiving::Taking;
use super::{Core, CoreHands, Hands, Outcome, Why};
use crate::crossing::bundle::Total;
use crate::crossing::ledger::{Crossing, CrossingId, Landing, Phase};
use crate::crossing::parcel::PIECE;
use crate::order::Action;
use crate::peers::MachineId;

const TRIES: usize = 4;
const BETWEEN_TRIES: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lost {
    Line,
    NotConfirmed,
}

pub trait Far: Sync {
    fn machine(&self) -> MachineId;
    fn begin(&self, moving: &Moving) -> impl Future<Output = Result<Outcome, Lost>> + Send;
    fn follow(&self, following: &Following) -> impl Future<Output = Result<Outcome, Lost>> + Send;
    fn piece(
        &self,
        crossing: &CrossingId,
        at: u64,
    ) -> impl Future<Output = Result<Result<Vec<u8>, Why>, Lost>> + Send;
    fn give_piece(
        &self,
        crossing: &CrossingId,
        at: u64,
        piece: &[u8],
    ) -> impl Future<Output = Result<Result<u64, Why>, Lost>> + Send;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Because {
    Refused(Why),
    NotConfirmed,
    LineLost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Moved {
    Arrived(Arrival),
    Stayed(Because),
    Unsettled(Because),
}

impl From<Lost> for Because {
    fn from(why: Lost) -> Self {
        match why {
            Lost::Line => Self::LineLost,
            Lost::NotConfirmed => Self::NotConfirmed,
        }
    }
}

impl CoreHands {
    pub async fn send_away(
        &self,
        far: &impl Far,
        agent: &str,
        landing: Landing,
        told: &(dyn Fn(u64, Total) + Send + Sync),
    ) -> Moved {
        let core = &self.0;
        let Ok(_alone) = core.conducting.try_lock() else {
            return Moved::Stayed(Because::Refused(Why::OneAtATime));
        };
        let Some(crossing) = random_crossing() else {
            return Moved::Stayed(Because::Refused(Why::Failed));
        };
        let giving = Moving::Give(Giving {
            crossing: crossing.clone(),
            agent: agent.to_owned(),
        });
        let total = match self.locally(far.machine(), Action::Move, &giving).await {
            Outcome::Leaving(Leaving { total, .. }) => total,
            Outcome::NotDone(why) => {
                let because = Some(Because::Refused(why));
                return self.end_of(far, &crossing, because).await;
            }
            _ => return Moved::Unsettled(Because::Refused(Why::Failed)),
        };
        let taking = Taking {
            crossing: crossing.clone(),
            agent: agent.to_owned(),
            total,
            landing,
        };
        let because = self.carry_there(far, taking, told).await.err();
        self.end_of(far, &crossing, because).await
    }

    pub async fn bring_here(
        &self,
        far: &impl Far,
        agent: &str,
        landing: Landing,
        told: &(dyn Fn(u64, Total) + Send + Sync),
    ) -> Moved {
        let core = &self.0;
        let Ok(_alone) = core.conducting.try_lock() else {
            return Moved::Stayed(Because::Refused(Why::OneAtATime));
        };
        let Some(crossing) = random_crossing() else {
            return Moved::Stayed(Because::Refused(Why::Failed));
        };
        if let Err(why) = core.ask_for(far.machine(), &crossing, agent, landing).await {
            return Moved::Stayed(Because::Refused(why));
        }
        let because = self.carry_here(far, &crossing, agent, told).await.err();
        self.end_of(far, &crossing, because).await
    }

    pub async fn settle(&self, far: &impl Far) -> Vec<(CrossingId, Moved)> {
        let _alone = self.0.conducting.lock().await;
        let mut ends = Vec::new();
        for known in self.0.open_with(far.machine()) {
            let end = self.end_of(far, &known.id, Some(Because::LineLost)).await;
            ends.push((known.id, end));
        }
        ends
    }

    async fn carry_there(
        &self,
        far: &impl Far,
        taking: Taking,
        told: &(dyn Fn(u64, Total) + Send + Sync),
    ) -> Result<(), Because> {
        let (id, total) = (taking.crossing.clone(), taking.total);
        let mut at = have(far.begin(&Moving::Take(taking)).await?)?;
        let mut tries = 0;
        while at < total.bytes {
            told(at, total);
            let piece = self.0.piece(far.machine(), &id, at).await;
            let piece = piece.map_err(Because::Refused)?;
            let kept = match far.give_piece(&id, at, &piece).await {
                Ok(kept) => {
                    let kept = kept.map_err(Because::Refused)?;
                    if kept <= at {
                        again(&mut tries, Lost::Line).await?;
                    }
                    kept
                }
                Err(why) => {
                    again(&mut tries, why).await?;
                    let asked = Following::Have {
                        crossing: id.clone(),
                    };
                    match far.follow(&asked).await {
                        Ok(answer) => have(answer)?,
                        Err(_) => at,
                    }
                }
            };
            if kept > at {
                tries = 0;
            }
            at = kept;
        }
        told(at, total);
        Ok(())
    }

    async fn carry_here(
        &self,
        far: &impl Far,
        id: &CrossingId,
        agent: &str,
        told: &(dyn Fn(u64, Total) + Send + Sync),
    ) -> Result<(), Because> {
        let giving = Moving::Give(Giving {
            crossing: id.clone(),
            agent: agent.to_owned(),
        });
        let total = match far.begin(&giving).await? {
            Outcome::Leaving(Leaving { total, .. }) => total,
            Outcome::NotDone(why) => return Err(Because::Refused(why)),
            _ => return Err(Because::Refused(Why::NotUnderstood)),
        };
        let there = far.machine();
        let taken = self.0.take_what_was_asked(there, id, total).await;
        let mut at = taken.map_err(Because::Refused)?;
        let mut tries = 0;
        while at < total.bytes {
            told(at, total);
            let piece = match far.piece(id, at).await {
                Ok(piece) => piece.map_err(Because::Refused)?,
                Err(why) => {
                    again(&mut tries, why).await?;
                    continue;
                }
            };
            if piece.is_empty() || piece.len() > PIECE {
                return Err(Because::Refused(Why::NotUnderstood));
            }
            tries = 0;
            let kept = self.0.keep(there, id, at, piece).await;
            at = kept.map_err(Because::Refused)?;
        }
        told(at, total);
        Ok(())
    }

    async fn end_of(&self, far: &impl Far, id: &CrossingId, because: Option<Because>) -> Moved {
        let there = far.machine();
        let why = because.unwrap_or(Because::LineLost);
        let known = match self.0.known(id) {
            Ok(Some(known)) => known,
            Ok(None) => return Moved::Stayed(why),
            Err(_) => return Moved::Unsettled(why),
        };
        match known.phase {
            Phase::Sent => self.end_there(far, &known, because).await,
            Phase::Released => Moved::Arrived(Arrival::Awake),
            Phase::Paused | Phase::Back => Moved::Stayed(why),
            Phase::Asked | Phase::Receiving | Phase::Waking | Phase::Arrived | Phase::Dead => {
                let landing = Following::Land {
                    crossing: id.clone(),
                };
                let mut because = because;
                if because.is_none() && known.phase == Phase::Receiving {
                    let landed = self.locally(there, Action::Follow, &landing).await;
                    if let Outcome::NotDone(why) = landed {
                        because = Some(Because::Refused(why));
                    } else if let Outcome::Followed(Followed::Arrived(arrival)) = landed {
                        return self.tell_it_arrived(far, &known, arrival).await;
                    }
                }
                let fate = Following::Fate {
                    crossing: id.clone(),
                    agent: known.agent.clone(),
                };
                match self.locally(there, Action::Follow, &fate).await {
                    Outcome::Followed(Followed::Arrived(arrival)) => {
                        self.tell_it_arrived(far, &known, arrival).await
                    }
                    Outcome::Followed(Followed::NeverArrives) => {
                        let why = because.unwrap_or(Because::LineLost);
                        self.tell_it_never_arrives(far, &known, why).await
                    }
                    _ => Moved::Unsettled(why),
                }
            }
        }
    }

    async fn end_there(&self, far: &impl Far, known: &Crossing, because: Option<Because>) -> Moved {
        let there = far.machine();
        let (id, agent) = (known.id.clone(), known.agent.clone());
        let mut because = because;
        let mut arrival = None;
        if because.is_none() {
            let landing = Following::Land {
                crossing: id.clone(),
            };
            match far.follow(&landing).await {
                Ok(Outcome::Followed(Followed::Arrived(how))) => arrival = Some(how),
                Ok(Outcome::NotDone(why)) => because = Some(Because::Refused(why)),
                _ => because = Some(Because::LineLost),
            }
        }
        let why = because.unwrap_or(Because::LineLost);
        if arrival.is_none() {
            let fate = Following::Fate {
                crossing: id.clone(),
                agent,
            };
            match insist(|| far.follow(&fate)).await {
                Some(Outcome::Followed(Followed::Arrived(how))) => arrival = Some(how),
                Some(Outcome::Followed(Followed::NeverArrives)) => {
                    let back = Following::Back { crossing: id };
                    return match self.locally(there, Action::Follow, &back).await {
                        Outcome::Followed(Followed::Back) => Moved::Stayed(why),
                        Outcome::Followed(Followed::BackAsleep) => {
                            Moved::Stayed(Because::Refused(Why::StoppedNotBack))
                        }
                        Outcome::Followed(Followed::CopyAwake) => {
                            Moved::Stayed(Because::Refused(Why::CopyAwake))
                        }
                        Outcome::NotDone(why) => Moved::Unsettled(Because::Refused(why)),
                        _ => Moved::Unsettled(why),
                    };
                }
                Some(Outcome::NotDone(why)) => return Moved::Unsettled(Because::Refused(why)),
                _ => return Moved::Unsettled(why),
            }
        }
        let (Some(arrival), Some(total)) = (arrival, known.total) else {
            return Moved::Unsettled(why);
        };
        let release = Following::Release {
            crossing: id,
            total,
        };
        match self.locally(there, Action::Follow, &release).await {
            Outcome::Followed(Followed::Released { .. }) => Moved::Arrived(arrival),
            Outcome::NotDone(why) => Moved::Unsettled(Because::Refused(why)),
            _ => Moved::Unsettled(why),
        }
    }

    async fn tell_it_arrived(&self, far: &impl Far, known: &Crossing, arrival: Arrival) -> Moved {
        let Ok(Some(Crossing {
            total: Some(total), ..
        })) = self.0.known(&known.id)
        else {
            return Moved::Unsettled(Because::Refused(Why::CrossingsUnread));
        };
        let release = Following::Release {
            crossing: known.id.clone(),
            total,
        };
        match insist(|| far.follow(&release)).await {
            Some(Outcome::Followed(Followed::Released { .. })) => {
                self.0.is_told(&known.id);
                Moved::Arrived(arrival)
            }
            Some(Outcome::NotDone(why)) => Moved::Unsettled(Because::Refused(why)),
            _ => Moved::Unsettled(Because::LineLost),
        }
    }

    async fn tell_it_never_arrives(
        &self,
        far: &impl Far,
        known: &Crossing,
        because: Because,
    ) -> Moved {
        let back = Following::Back {
            crossing: known.id.clone(),
        };
        let ended = match insist(|| far.follow(&back)).await {
            Some(Outcome::Followed(Followed::Back)) => because,
            Some(Outcome::NotDone(Why::CrossingClosed)) => because,
            Some(Outcome::Followed(Followed::BackAsleep)) => Because::Refused(Why::StoppedNotBack),
            Some(Outcome::Followed(Followed::CopyAwake)) => Because::Refused(Why::CopyAwake),
            Some(Outcome::NotDone(why)) => return Moved::Unsettled(Because::Refused(why)),
            _ => return Moved::Unsettled(because),
        };
        self.0.is_told(&known.id);
        Moved::Stayed(ended)
    }

    async fn locally(&self, there: MachineId, action: Action, data: &impl Serialize) -> Outcome {
        match serde_json::to_string(data) {
            Ok(data) => self.act(there, action, &data, &|| true).await,
            Err(_) => Outcome::NotDone(Why::Failed),
        }
    }
}

impl Core {
    fn known(&self, id: &CrossingId) -> Result<Option<Crossing>, Why> {
        self.mover()?.arrivals.ledger().get(id).map_err(refused)
    }

    fn is_told(&self, id: &CrossingId) {
        if let Ok(mover) = self.mover() {
            let _is_kept = mover.arrivals.ledger().told(id).is_ok();
        }
    }

    fn open_with(&self, there: MachineId) -> Vec<Crossing> {
        let Ok(mover) = self.mover() else {
            return Vec::new();
        };
        let mut open = mover.arrivals.ledger().all_readable().unwrap_or_default();
        open.retain(|known| known.with == there && known.is_open());
        open
    }

    async fn ask_for(
        self: &Arc<Self>,
        there: MachineId,
        id: &CrossingId,
        agent: &str,
        landing: Landing,
    ) -> Result<(), Why> {
        let _turn = self.changing.lock().await;
        self.close_what_was_waking().await?;
        self.can_land(agent, &landing, true).await?;
        let ledger = self.mover()?.arrivals.ledger();
        ledger
            .asking(id, there, agent, landing, now())
            .map_err(refused)
    }

    async fn take_what_was_asked(
        &self,
        there: MachineId,
        id: &CrossingId,
        total: Total,
    ) -> Result<u64, Why> {
        let _turn = self.changing.lock().await;
        let mover = self.mover()?;
        mover.has_room(total)?;
        let asked = mover.arrivals.ledger().asked(id, there, total, now());
        let incoming = asked.map_err(refused)?;
        incoming.have().map_err(|_| Why::CrossingsUnread)
    }
}

async fn insist<F: Future<Output = Result<Outcome, Lost>>>(ask: impl Fn() -> F) -> Option<Outcome> {
    let mut tries = 0;
    loop {
        match ask().await {
            Ok(answer) => return Some(answer),
            Err(why) => again(&mut tries, why).await.ok()?,
        }
    }
}

async fn again(tries: &mut usize, why: Lost) -> Result<(), Because> {
    *tries += 1;
    if *tries >= TRIES || why == Lost::NotConfirmed {
        return Err(why.into());
    }
    tokio::time::sleep(BETWEEN_TRIES).await;
    Ok(())
}

fn have(answer: Outcome) -> Result<u64, Because> {
    match answer {
        Outcome::Followed(Followed::Have(have)) => Ok(have),
        Outcome::NotDone(why) => Err(Because::Refused(why)),
        _ => Err(Because::Refused(Why::NotUnderstood)),
    }
}
