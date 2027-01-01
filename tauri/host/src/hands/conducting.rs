use std::pin::Pin;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use serde::Serialize;
use tokio::time::Instant;

use super::carrying::{CodeThere, Digest, Looking, Room, Wanted, WithCode};
use super::moving::{
    Arrival, Followed, Following, Giving, Leaving, Moving, now, random_crossing, refused,
};
use super::receiving::{Comes, Taking};
use super::stuck::May;
use super::{Core, CoreHands, Outcome, Why};
use crate::code::repo::Sha;
use crate::crossing::bundle::Total;
use crate::crossing::ledger::{Crossing, CrossingId, Fate, Landing, LeftOut, Phase, Proof};
use crate::crossing::parcel::PIECE;
use crate::order::Action;
use crate::peers::MachineId;

pub const BIG: u64 = 50 * 1024 * 1024;
const TRIES: usize = 4;
const MOST_SHOWN: usize = 300;
const BETWEEN_TRIES: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lost {
    NeverSent,
    Line,
    NotConfirmed,
    BoxFailed,
    Forgotten,
    JoinAgain,
}

pub trait Orders: Sync {
    fn order(
        &self,
        action: Action,
        data: &str,
        is_cancelled: Cancelled<'_>,
    ) -> impl Future<Output = Result<Outcome, Lost>> + Send;
}

pub trait Far: Sync {
    fn machine(&self) -> MachineId;
    fn begin(
        &self,
        moving: &Moving,
        is_cancelled: Cancelled<'_>,
    ) -> impl Future<Output = Result<Outcome, Lost>> + Send;
    fn follow(&self, following: &Following) -> impl Future<Output = Result<Outcome, Lost>> + Send;
    fn look(
        &self,
        looking: &Looking,
        is_cancelled: Cancelled<'_>,
    ) -> impl Future<Output = Result<Outcome, Lost>> + Send;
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
    fn is_direct(&self) -> impl Future<Output = Result<bool, Lost>> + Send;
}

pub(super) struct Until<'a, F> {
    far: &'a F,
    patience: Duration,
    end: OnceLock<Instant>,
}

impl<'a, F: Far> Until<'a, F> {
    pub(super) const fn since_the_first_question(far: &'a F, patience: Duration) -> Self {
        Self {
            far,
            patience,
            end: OnceLock::new(),
        }
    }

    async fn within<T>(&self, asked: impl Future<Output = Result<T, Lost>>) -> Result<T, Lost> {
        let end = self.end.get_or_init(|| Instant::now() + self.patience);
        let answer = tokio::time::timeout_at(*end, asked).await;
        answer.unwrap_or(Err(Lost::NeverSent))
    }
}

impl<F: Far> Far for Until<'_, F> {
    fn machine(&self) -> MachineId {
        self.far.machine()
    }

    async fn begin(&self, moving: &Moving, is_cancelled: Cancelled<'_>) -> Result<Outcome, Lost> {
        self.within(self.far.begin(moving, is_cancelled)).await
    }

    async fn follow(&self, following: &Following) -> Result<Outcome, Lost> {
        self.within(self.far.follow(following)).await
    }

    async fn look(&self, looking: &Looking, is_cancelled: Cancelled<'_>) -> Result<Outcome, Lost> {
        self.within(self.far.look(looking, is_cancelled)).await
    }

    async fn piece(&self, crossing: &CrossingId, at: u64) -> Result<Result<Vec<u8>, Why>, Lost> {
        self.within(self.far.piece(crossing, at)).await
    }

    async fn give_piece(
        &self,
        crossing: &CrossingId,
        at: u64,
        piece: &[u8],
    ) -> Result<Result<u64, Why>, Lost> {
        self.within(self.far.give_piece(crossing, at, piece)).await
    }

    async fn is_direct(&self) -> Result<bool, Lost> {
        self.within(self.far.is_direct()).await
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Because {
    Refused(Why),
    NotConfirmed,
    BoxFailed,
    LineLost,
    Cancelled,
    TwoAwake,
    Forgotten,
    JoinAgain,
    NoAnswer,
}

pub type Told<'a> = &'a (dyn Fn(u64, Total) + Send + Sync + 'a);
pub type Cancelled<'a> = &'a (dyn Fn() -> bool + Send + Sync + 'a);

pub type OpensWithout<'a> = &'a (dyn Fn(LeftOut) + Send + Sync + 'a);
pub type Said<'a> = Pin<Box<dyn Future<Output = Result<(), Because>> + Send + 'a>>;
pub type GoesBig<'a> = &'a (dyn Fn(u64) -> Said<'a> + Send + Sync + 'a);

#[derive(Clone, Copy)]
pub struct Errand<'a> {
    pub told: Told<'a>,
    pub is_cancelled: Cancelled<'a>,
    pub opens_without: OpensWithout<'a>,
    pub big: u64,
    pub goes_big: GoesBig<'a>,
    pub code: Option<WithCode<'a>>,
}

impl Errand<'_> {
    fn goes_ahead(&self) -> Result<(), Because> {
        if (self.is_cancelled)() {
            return Err(Because::Cancelled);
        }
        Ok(())
    }

    async fn may_carry(&self, far: &impl Far, total: Total) -> Result<(), Because> {
        if (self.is_cancelled)() {
            return Err(Because::Cancelled);
        }
        if total.bytes <= self.big || far.is_direct().await? {
            return Ok(());
        }
        (self.goes_big)(total.bytes).await
    }

    fn goes_on(&self, at: u64, total: Total) -> Result<(), Because> {
        (self.told)(at, total);
        if (self.is_cancelled)() {
            return Err(Because::Cancelled);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Moved {
    Arrived(Arrival),
    ArrivedStillListed(Arrival),
    Stayed(Because),
    Unsettled(Because),
}

const fn arrived(arrival: Arrival, still_listed: bool) -> Moved {
    if still_listed {
        Moved::ArrivedStillListed(arrival)
    } else {
        Moved::Arrived(arrival)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct KeptHere {
    pub crossing: CrossingId,
    pub name: Option<String>,
    pub folder: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<Sha>,
}

#[derive(Clone, Copy)]
enum Asked {
    NotYet(Option<Digest>),
    Never(Because),
    MayBeAwake,
}

impl Asked {
    const fn because(self) -> Option<Because> {
        match self {
            Self::NotYet(_) => None,
            Self::Never(why) => Some(why),
            Self::MayBeAwake => Some(Because::LineLost),
        }
    }

    const fn accepted(self) -> Option<Digest> {
        match self {
            Self::NotYet(accepted) => accepted,
            Self::Never(_) | Self::MayBeAwake => None,
        }
    }
}

impl From<Lost> for Because {
    fn from(why: Lost) -> Self {
        match why {
            Lost::Line | Lost::NeverSent => Self::LineLost,
            Lost::NotConfirmed => Self::NotConfirmed,
            Lost::BoxFailed => Self::BoxFailed,
            Lost::Forgotten => Self::Forgotten,
            Lost::JoinAgain => Self::JoinAgain,
        }
    }
}

impl CoreHands {
    pub async fn send_away(
        &self,
        far: &impl Far,
        agent: &str,
        landing: Landing,
        errand: Errand<'_>,
    ) -> Moved {
        let core = &self.0;
        let Ok(_alone) = core.conducting.try_lock() else {
            return Moved::Stayed(Because::Refused(Why::OneAtATime));
        };
        let Some(crossing) = random_crossing() else {
            return Moved::Stayed(Because::Refused(Why::Failed));
        };
        let mut landing = landing;
        landing.through = match core.through_of(agent, far.machine()) {
            Ok(through) => through,
            Err(why) => return Moved::Stayed(Because::Refused(why)),
        };
        let fits = Following::Fits {
            agent: agent.to_owned(),
            landing: landing.clone(),
        };
        match insist(|| far.follow(&fits)).await {
            Ok(Outcome::Followed(Followed::Fits(left_out))) => (errand.opens_without)(left_out),
            Ok(Outcome::NotDone(why)) => return Moved::Stayed(Because::Refused(why)),
            Ok(_) => return Moved::Stayed(Because::LineLost),
            Err(why) => return Moved::Stayed(why.into()),
        }
        if (errand.is_cancelled)() {
            return Moved::Stayed(Because::Cancelled);
        }
        let code = match self.code_to_send(far, agent, &landing, errand).await {
            Ok(code) => code,
            Err(why) => return Moved::Stayed(why),
        };
        let accepted = code.as_ref().and_then(|code| code.accepted);
        let giving = Moving::Give(Giving {
            kind: landing.kind,
            crossing: crossing.clone(),
            agent: agent.to_owned(),
            code,
        });
        let total = match self.locally(far.machine(), Action::Move, &giving).await {
            Outcome::Leaving(Leaving { total, .. }) => total,
            Outcome::NotDone(why) => {
                let because = Because::Refused(why);
                return self.end_of(far, &crossing, Asked::Never(because)).await;
            }
            _ => return Moved::Unsettled(Because::Refused(Why::Failed)),
        };
        let taking = Taking {
            crossing: crossing.clone(),
            agent: agent.to_owned(),
            total,
            landing,
        };
        if let Err(why) = errand.may_carry(far, total).await {
            let back = core.never_sent(&crossing).await;
            return stayed(back, why);
        }
        let begun = far
            .begin(&Moving::Take(taking.clone()), errand.is_cancelled)
            .await;
        let at = match begun {
            Ok(answer) => have(answer),
            Err(
                why @ (Lost::NeverSent
                | Lost::NotConfirmed
                | Lost::BoxFailed
                | Lost::Forgotten
                | Lost::JoinAgain),
            ) => {
                let back = core.never_sent(&crossing).await;
                let why = if (errand.is_cancelled)() {
                    Because::Cancelled
                } else {
                    why.into()
                };
                return stayed(back, why);
            }
            Err(why) => Err(why.into()),
        };
        let at = match at {
            Ok(at) => at,
            Err(why) => return self.end_of(far, &crossing, Asked::Never(why)).await,
        };
        let carried = self.carry_there(far, taking, at, errand).await;
        let asked = carried.map_or_else(Asked::Never, |()| Asked::NotYet(accepted));
        self.end_of(far, &crossing, asked).await
    }

    pub async fn bring_here(
        &self,
        far: &impl Far,
        agent: &str,
        landing: Landing,
        errand: Errand<'_>,
    ) -> Moved {
        let core = &self.0;
        let Ok(_alone) = core.conducting.try_lock() else {
            return Moved::Stayed(Because::Refused(Why::OneAtATime));
        };
        let Some(crossing) = random_crossing() else {
            return Moved::Stayed(Because::Refused(Why::Failed));
        };
        if let Err(why) = errand.goes_ahead() {
            return Moved::Stayed(why);
        }
        let code = match self.code_to_bring(far, agent, &landing, errand).await {
            Ok(code) => code,
            Err(why) => return Moved::Stayed(why),
        };
        let kind = landing.kind;
        match core.ask_for(far.machine(), &crossing, agent, landing).await {
            Ok(left_out) => (errand.opens_without)(left_out),
            Err(why) => return Moved::Stayed(Because::Refused(why)),
        }
        let giving = Giving {
            kind,
            crossing: crossing.clone(),
            agent: agent.to_owned(),
            code,
        };
        let asked = match self.carry_here(far, giving, errand).await {
            Ok(()) => match self.accepts_what_came(far, &crossing, errand).await {
                Ok(accepted) => Asked::NotYet(accepted),
                Err(why) => Asked::Never(why),
            },
            Err(why) => Asked::Never(why),
        };
        self.end_of(far, &crossing, asked).await
    }

    pub fn has_one_open(&self) -> bool {
        let Ok((known, unreadable)) = self.crossings() else {
            return true;
        };
        unreadable > 0 || known.iter().any(Crossing::is_open)
    }

    pub fn is_open_with(&self, there: MachineId) -> bool {
        !self.0.open_with(there).is_empty()
    }

    pub fn crossing(&self, id: &CrossingId) -> Option<Crossing> {
        self.0.known(id).ok()?
    }

    pub async fn settle_one(
        &self,
        far: &impl Far,
        id: &CrossingId,
        patience: Duration,
    ) -> Result<Moved, Why> {
        let alone = tokio::time::timeout(patience, self.0.conducting.lock()).await;
        let _alone = alone.map_err(|_| Why::OneAtATime)?;
        let far = Until {
            far,
            patience,
            end: OnceLock::from(Instant::now() + patience),
        };
        Ok(self.end_of(&far, id, Asked::MayBeAwake).await)
    }

    pub async fn settle(&self, far: &impl Far) -> Vec<(CrossingId, Moved)> {
        let _alone = self.0.conducting.lock().await;
        let mut ends = Vec::new();
        for known in self.0.open_with(far.machine()) {
            let end = self.end_of(far, &known.id, Asked::MayBeAwake).await;
            ends.push((known.id, end));
        }
        ends
    }

    async fn code_to_send(
        &self,
        far: &impl Far,
        agent: &str,
        landing: &Landing,
        errand: Errand<'_>,
    ) -> Result<Option<Wanted>, Because> {
        let Some(code) = errand.code else {
            return Ok(None);
        };
        let here = self.0.code_there(agent).await.map_err(Because::Refused)?;
        let roots = here.offer.roots.clone();
        let asked = Looking::Room {
            agent: agent.to_owned(),
            landing: landing.clone(),
            offer: here.offer,
        };
        let room = room(insist(|| far.look(&asked, errand.is_cancelled)).await?)?;
        if room.guards != Some(here.guards) {
            let orders = self.0.everything_that_orders_claude(agent, &here.seen);
            let orders = orders.await.map_err(Because::Refused)?;
            let is_what_goes = orders.sha256 == here.guards;
            let roots = landing.through.is_none().then_some(roots.as_slice());
            let says = self.0.person_accepts(orders, roots, code.accepts);
            if !(is_what_goes && says.await.map_err(Because::Refused)?) {
                return Err(Because::Refused(Why::CodeNotAccepted));
            }
        }
        Ok(Some(Wanted {
            seen: code.seen.clone(),
            haves: room.haves,
            branch: room.branch,
            accepted: Some(here.guards),
        }))
    }

    async fn code_to_bring(
        &self,
        far: &impl Far,
        agent: &str,
        landing: &Landing,
        errand: Errand<'_>,
    ) -> Result<Option<Wanted>, Because> {
        let Some(code) = errand.code else {
            return Ok(None);
        };
        let asked = Looking::There {
            agent: agent.to_owned(),
        };
        let there = code_there(insist(|| far.look(&asked, errand.is_cancelled)).await?)?;
        let room = self
            .0
            .room_for(far.machine(), agent, landing, &there.offer)
            .await;
        let room = room.map_err(Because::Refused)?;
        Ok(Some(Wanted {
            seen: code.seen.clone(),
            haves: room.haves,
            branch: room.branch,
            accepted: None,
        }))
    }

    async fn accepts_what_came(
        &self,
        far: &impl Far,
        id: &CrossingId,
        errand: Errand<'_>,
    ) -> Result<Option<Digest>, Because> {
        let Some(code) = errand.code else {
            return Ok(None);
        };
        let came = self.0.what_came(far.machine(), id).await;
        let Some((came, roots)) = came.map_err(Because::Refused)? else {
            return Ok(None);
        };
        let digest = came.sha256;
        let says = self.0.person_accepts(came, roots.as_deref(), code.accepts);
        if says.await.map_err(Because::Refused)? {
            Ok(Some(digest))
        } else {
            Err(Because::Refused(Why::CodeNotAccepted))
        }
    }

    async fn carry_there(
        &self,
        far: &impl Far,
        taking: Taking,
        at: u64,
        errand: Errand<'_>,
    ) -> Result<(), Because> {
        let (id, total) = (taking.crossing.clone(), taking.total);
        let mut at = at;
        let mut tries = 0;
        while at < total.bytes {
            errand.goes_on(at, total)?;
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
        errand.goes_on(at, total)
    }

    async fn carry_here(
        &self,
        far: &impl Far,
        giving: Giving,
        errand: Errand<'_>,
    ) -> Result<(), Because> {
        let id = &giving.crossing.clone();
        let giving = Moving::Give(giving);
        let begun = if (errand.is_cancelled)() {
            Err(Lost::NeverSent)
        } else {
            far.begin(&giving, errand.is_cancelled).await
        };
        if let Err(
            Lost::NeverSent
            | Lost::NotConfirmed
            | Lost::BoxFailed
            | Lost::Forgotten
            | Lost::JoinAgain,
        ) = begun
        {
            self.0.never_asked(id).await;
            if (errand.is_cancelled)() {
                return Err(Because::Cancelled);
            }
        }
        let (total, through) = match begun? {
            Outcome::Leaving(Leaving { total, through, .. }) => (total, through),
            Outcome::NotDone(why) => return Err(Because::Refused(why)),
            _ => return Err(Because::Refused(Why::NotUnderstood)),
        };
        let there = far.machine();
        let taken = self.0.take_what_was_asked(there, id, total, through).await;
        let (mut at, left_out) = taken.map_err(Because::Refused)?;
        if through.is_some() {
            (errand.opens_without)(left_out);
        }
        if at < total.bytes {
            errand.may_carry(far, total).await?;
        }
        let mut tries = 0;
        while at < total.bytes {
            errand.goes_on(at, total)?;
            let piece = match far.piece(id, at).await {
                Ok(piece) => piece.map_err(Because::Refused)?,
                Err(why) => {
                    again(&mut tries, why).await?;
                    continue;
                }
            };
            if piece.is_empty() || piece.len() as u64 > (total.bytes - at).min(PIECE as u64) {
                return Err(Because::Refused(Why::NotUnderstood));
            }
            tries = 0;
            let kept = self.0.keep(there, id, at, piece).await;
            at = kept.map_err(Because::Refused)?;
        }
        errand.goes_on(at, total)
    }

    async fn end_of(&self, far: &impl Far, id: &CrossingId, asked: Asked) -> Moved {
        let because = asked.because();
        let there = far.machine();
        let why = because.unwrap_or(Because::LineLost);
        let known = match self.0.known(id) {
            Ok(Some(known)) => known,
            Ok(None) => return Moved::Stayed(why),
            Err(_) => return Moved::Unsettled(why),
        };
        match known.phase {
            Phase::Sent => self.end_there(far, &known, asked).await,
            Phase::Released => Moved::Arrived(Arrival::Awake),
            Phase::Back if known.is_open() => self.end_of_two(far, &known, why).await,
            Phase::Paused | Phase::Back | Phase::GaveWay => Moved::Stayed(why),
            Phase::Dead if !known.is_open() => Moved::Stayed(why),
            Phase::Asked | Phase::Receiving | Phase::Waking | Phase::Arrived | Phase::Dead => {
                let landing = Following::Land {
                    crossing: id.clone(),
                    accepted: asked.accepted(),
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

    async fn end_of_two(&self, far: &impl Far, known: &Crossing, why: Because) -> Moved {
        let there = far.machine();
        let id = &known.id;
        let fate = Following::Fate {
            crossing: id.clone(),
            agent: known.agent.clone(),
        };
        let arrival = match insist(|| far.follow(&fate)).await {
            Ok(Outcome::Followed(Followed::NeverArrives)) => {
                self.0.is_told(id);
                return Moved::Stayed(why);
            }
            Ok(Outcome::Followed(Followed::GaveWay)) => {
                let _is_known_there = self.0.tells_of_two(far, id).await;
                self.0.is_told(id);
                return Moved::Stayed(why);
            }
            Ok(Outcome::Followed(Followed::Arrived(arrival))) => arrival,
            Ok(Outcome::NotDone(why)) => return Moved::Unsettled(Because::Refused(why)),
            _ => return Moved::Unsettled(why),
        };
        if self.0.tells_of_two(far, id).await == Err(Because::LineLost) {
            return Moved::Unsettled(Because::LineLost);
        }
        let Some(total) = known.total else {
            return Moved::Unsettled(Because::Refused(Why::CrossingsUnread));
        };
        let release = Following::Release {
            crossing: id.clone(),
            total,
        };
        match self.locally(there, Action::Follow, &release).await {
            Outcome::Followed(Followed::Released { still_listed }) => {
                return arrived(arrival, still_listed);
            }
            Outcome::Followed(Followed::ThePersonTurnedItOn) => {}
            Outcome::NotDone(why) => return Moved::Unsettled(Because::Refused(why)),
            _ => return Moved::Unsettled(why),
        }
        let way = Following::GiveWay {
            crossing: id.clone(),
        };
        match insist(|| far.follow(&way)).await {
            Ok(Outcome::Followed(Followed::GaveWay)) => {
                self.0.is_told(id);
                Moved::Stayed(why)
            }
            Ok(Outcome::NotDone(Why::StillRunning)) => Moved::Unsettled(Because::TwoAwake),
            Ok(Outcome::NotDone(why)) => Moved::Unsettled(Because::Refused(why)),
            _ => Moved::Unsettled(why),
        }
    }

    async fn end_there(&self, far: &impl Far, known: &Crossing, asked: Asked) -> Moved {
        let there = far.machine();
        let (id, agent) = (known.id.clone(), known.agent.clone());
        let mut because = asked.because();
        let never_told_to_wake = matches!(asked, Asked::Never(_));
        let mut arrival = None;
        if because.is_none() {
            let landing = Following::Land {
                crossing: id.clone(),
                accepted: asked.accepted(),
            };
            match insist(|| far.follow(&landing)).await {
                Ok(Outcome::Followed(Followed::Arrived(how))) => arrival = Some(how),
                Ok(Outcome::NotDone(why)) => because = Some(Because::Refused(why)),
                Ok(_) => because = Some(Because::LineLost),
                Err(why) => because = Some(why.into()),
            }
        }
        let why = because.unwrap_or(Because::LineLost);
        if arrival.is_none() {
            let fate = Following::Fate {
                crossing: id.clone(),
                agent,
            };
            let fate = insist(|| far.follow(&fate)).await;
            let is_gone = fate == Err(Lost::Forgotten);
            match fate {
                Ok(Outcome::Followed(Followed::Arrived(how))) => arrival = Some(how),
                Ok(Outcome::NotDone(why)) => return Moved::Unsettled(Because::Refused(why)),
                Ok(Outcome::Followed(Followed::NeverArrives)) => {
                    return self.back_here(there, id, why).await;
                }
                _ if is_gone && never_told_to_wake => {
                    return self.back_here(there, id, Because::Forgotten).await;
                }
                _ if is_gone => return Moved::Unsettled(Because::Forgotten),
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
            Outcome::Followed(Followed::Released { still_listed }) => {
                arrived(arrival, still_listed)
            }
            Outcome::NotDone(why) => Moved::Unsettled(Because::Refused(why)),
            _ => Moved::Unsettled(why),
        }
    }

    async fn back_here(&self, there: MachineId, id: CrossingId, why: Because) -> Moved {
        let back = Following::Back { crossing: id };
        let back = match self.locally(there, Action::Follow, &back).await {
            Outcome::Followed(followed) => Ok(followed),
            Outcome::NotDone(why) => Err(why),
            _ => Err(Why::Failed),
        };
        stayed(back, why)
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
            Ok(Outcome::Followed(Followed::Released { still_listed })) => {
                self.0.is_told(&known.id);
                arrived(arrival, still_listed)
            }
            Ok(Outcome::Followed(Followed::ThePersonTurnedItOn)) => {
                if self.0.tells_of_two(far, &known.id).await == Err(Because::LineLost) {
                    return Moved::Unsettled(Because::LineLost);
                }
                let way = Following::GiveWay {
                    crossing: known.id.clone(),
                };
                match self.locally(far.machine(), Action::Follow, &way).await {
                    Outcome::Followed(Followed::GaveWay) => Moved::Stayed(Because::LineLost),
                    Outcome::NotDone(Why::StillRunning) => Moved::Unsettled(Because::TwoAwake),
                    Outcome::NotDone(why) => Moved::Unsettled(Because::Refused(why)),
                    _ => Moved::Unsettled(Because::LineLost),
                }
            }
            Ok(Outcome::NotDone(why)) => Moved::Unsettled(Because::Refused(why)),
            Err(Lost::Forgotten) => {
                self.0.is_told(&known.id);
                Moved::Arrived(arrival)
            }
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
            Ok(Outcome::Followed(Followed::Back)) => because,
            Ok(Outcome::NotDone(Why::CrossingClosed)) => because,
            Ok(Outcome::Followed(Followed::BackAsleep)) => Because::Refused(Why::StoppedNotBack),
            Ok(Outcome::Followed(Followed::CopyAwake)) => Because::Refused(Why::CopyAwake),
            Ok(Outcome::NotDone(why)) => return Moved::Unsettled(Because::Refused(why)),
            Err(Lost::Forgotten) => Because::Forgotten,
            _ => return Moved::Unsettled(because),
        };
        self.0.is_told(&known.id);
        Moved::Stayed(ended)
    }

    async fn locally(&self, there: MachineId, action: Action, data: &impl Serialize) -> Outcome {
        match serde_json::to_string(data) {
            Ok(data) => self.does(there, action, &data, &|| true).await,
            Err(_) => Outcome::NotDone(Why::Failed),
        }
    }
}

impl CoreHands {
    pub async fn turn_on_here(&self, id: &CrossingId, may: May) -> Result<Followed, Why> {
        let core = &self.0;
        let _alone = core.conducting.try_lock().map_err(|_| Why::OneAtATime)?;
        let _turn = core.changing.lock().await;
        core.close_what_was_waking().await?;
        let known = core.known(id)?.ok_or(Why::CrossingClosed)?;
        let holding = core.mover()?.arrivals.ledger().holding(&known.agent);
        let is_the_one = holding.map_err(refused)?.is_some_and(|it| it.id == *id);
        match (known.phase, may) {
            (_, May::TurnOn) if known.two.is_some() => Err(Why::CrossingClosed),
            (_, May::TurnOnAnyway) if core.waits_for_the_other(&known) => {
                core.the_person_turns_on(&known).await
            }
            (Phase::Paused, May::TurnOn) if is_the_one => core.back_from_pause(&known).await,
            (Phase::Arrived | Phase::Back, May::TurnOn) | (Phase::Sent, May::TurnOnAnyway)
                if is_the_one =>
            {
                core.the_person_turns_on(&known).await
            }
            _ => Err(Why::CrossingClosed),
        }
    }

    #[cfg(test)]
    pub async fn turn_on_here_anyway(&self, agent: &str) -> Result<Followed, Why> {
        let core = &self.0;
        let _alone = core.conducting.try_lock().map_err(|_| Why::OneAtATime)?;
        let _turn = core.changing.lock().await;
        core.close_what_was_waking().await?;
        let known = core.mover()?.arrivals.ledger().holding(agent);
        let known = known.map_err(refused)?.ok_or(Why::CrossingClosed)?;
        core.the_person_turns_on(&known).await
    }

    pub fn crossings(&self) -> Result<(Vec<Crossing>, usize), Why> {
        let ledger = self.0.mover()?.arrivals.ledger();
        let all = ledger.shown(MOST_SHOWN).map_err(refused)?;
        Ok((all, ledger.unreadable().map_err(refused)?))
    }

    pub fn kept_aside(&self) -> Result<Vec<KeptHere>, Why> {
        let all = self.0.mover()?.arrivals.ledger().all_readable();
        let kept = all.map_err(refused)?.into_iter().flat_map(|known| {
            let name = known.landing.map(|landing| landing.name);
            let code = known.kept_aside.map(|it| (it.folder, Some(it.commit)));
            let talk = known.kept_talk.map(|folder| (folder, None));
            let here = [code, talk].into_iter().flatten();
            here.map(move |(folder, commit)| KeptHere {
                crossing: known.id.clone(),
                name: name.clone(),
                folder,
                commit,
            })
            .collect::<Vec<_>>()
        });
        Ok(kept.take(MOST_SHOWN).collect())
    }

    pub async fn saw_kept_aside(&self, id: &CrossingId, is_talk: bool) -> Result<(), Why> {
        let _turn = self.0.changing.lock().await;
        let ledger = self.0.mover()?.arrivals.ledger();
        let seen = if is_talk {
            ledger.kept_talk(id, None)
        } else {
            ledger.kept_aside(id, None)
        };
        seen.map_err(refused)
    }

    pub async fn set_unreadable_aside(&self) -> Result<usize, Why> {
        let core = &self.0;
        let _alone = core.conducting.try_lock().map_err(|_| Why::OneAtATime)?;
        let _turn = core.changing.lock().await;
        let ledger = core.mover()?.arrivals.ledger();
        ledger.set_unreadable_aside().map_err(refused)
    }

    pub async fn cancel_coming(&self, id: &CrossingId) -> Result<Followed, Why> {
        let core = &self.0;
        let _turn = core.changing.lock().await;
        core.close_what_was_waking().await?;
        let known = core.known(id)?.ok_or(Why::CrossingClosed)?;
        core.fate(known.with, id, &known.agent).await
    }
}

impl Core {
    pub(super) async fn the_person_turns_on(&self, known: &Crossing) -> Result<Followed, Why> {
        let mover = self.mover()?;
        self.nobody_awake(&known.agent).await?;
        if let Some(landing) = &known.landing {
            self.preset_for(landing, Comes::of(known))?;
            self.folder_for(known)?;
        }
        let ledger = mover.arrivals.ledger();
        let wanted = ledger.the_person_wants_it_here(&known.id, known.with, now());
        wanted.map_err(refused)?;
        mover.arrivals.drop_leaving(&known.id);
        Ok(self.turn_on(known).await)
    }

    async fn never_sent(&self, id: &CrossingId) -> Result<Followed, Why> {
        let _turn = self.changing.lock().await;
        let mover = self.mover()?;
        let ledger = mover.arrivals.ledger();
        let known = ledger.get(id).map_err(refused)?;
        let known = known.filter(|known| known.phase == Phase::Sent);
        let known = known.ok_or(Why::CrossingClosed)?;
        let back = ledger.back(id, known.with, Some(Proof::NeverSent), now());
        back.map_err(refused)?;
        mover.arrivals.drop_leaving(id);
        Ok(self.turn_on(&known).await)
    }

    async fn never_asked(&self, id: &CrossingId) {
        let _turn = self.changing.lock().await;
        if self.stop_asking(id) {
            self.is_told(id);
        }
    }

    fn stop_asking(&self, id: &CrossingId) -> bool {
        let (Ok(mover), Ok(Some(known))) = (self.mover(), self.known(id)) else {
            return false;
        };
        let fate = mover.arrivals.fate(id, known.with, &known.agent, now());
        matches!(fate, Ok(Fate::NeverArrives))
    }

    pub(super) fn stop_what_was_asked(&self) {
        let Ok(mover) = self.mover() else { return };
        let all = mover.arrivals.ledger().all_readable().unwrap_or_default();
        for known in all {
            if known.is_brought && matches!(known.phase, Phase::Asked | Phase::Receiving) {
                let _is_dead = self.stop_asking(&known.id);
            }
        }
    }

    fn known(&self, id: &CrossingId) -> Result<Option<Crossing>, Why> {
        self.mover()?.arrivals.ledger().get(id).map_err(refused)
    }

    fn through_of(&self, agent: &str, there: MachineId) -> Result<Option<MachineId>, Why> {
        let ledger = self.mover()?.arrivals.ledger();
        ledger
            .through_other_than(agent, Some(there))
            .map_err(refused)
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
    ) -> Result<LeftOut, Why> {
        let _turn = self.changing.lock().await;
        self.close_what_was_waking().await?;
        let mut landing = landing;
        landing.through = self.through(there, agent, None)?;
        let comes = Comes {
            with: there,
            is_brought: true,
        };
        let left_out = self.can_land(agent, &landing, comes).await?;
        let ledger = self.mover()?.arrivals.ledger();
        let asking = ledger.asking(id, there, agent, landing, now());
        asking.map(|()| left_out).map_err(refused)
    }

    async fn take_what_was_asked(
        &self,
        there: MachineId,
        id: &CrossingId,
        total: Total,
        told: Option<MachineId>,
    ) -> Result<(u64, LeftOut), Why> {
        let _turn = self.changing.lock().await;
        let mover = self.mover()?;
        let known = self.known(id)?.ok_or(Why::CrossingClosed)?;
        let mut landing = known.landing.clone().ok_or(Why::CrossingClosed)?;
        landing.through = self.through(there, &known.agent, told)?;
        let left_out = self.preset_for(&landing, Comes::of(&known))?.left_out;
        mover.has_room(total)?;
        let asked = mover
            .arrivals
            .ledger()
            .asked(id, there, total, landing.through, now());
        let incoming = asked.map_err(refused)?;
        let have = incoming.have().map_err(|_| Why::CrossingsUnread)?;
        Ok((have, left_out))
    }
}

fn stayed(back: Result<Followed, Why>, why: Because) -> Moved {
    match back {
        Ok(Followed::Back) => Moved::Stayed(why),
        Ok(Followed::BackAsleep) => Moved::Stayed(Because::Refused(Why::StoppedNotBack)),
        Ok(Followed::CopyAwake) => Moved::Stayed(Because::Refused(Why::CopyAwake)),
        Ok(_) => Moved::Unsettled(why),
        Err(why) => Moved::Unsettled(Because::Refused(why)),
    }
}

pub(super) async fn insist<F: Future<Output = Result<Outcome, Lost>>>(
    ask: impl Fn() -> F,
) -> Result<Outcome, Lost> {
    let mut tries = 0;
    loop {
        match ask().await {
            Ok(answer) => return Ok(answer),
            Err(why) => again(&mut tries, why).await?,
        }
    }
}

async fn again(tries: &mut usize, why: Lost) -> Result<(), Lost> {
    *tries += 1;
    if *tries >= TRIES || why != Lost::Line {
        return Err(why);
    }
    tokio::time::sleep(BETWEEN_TRIES).await;
    Ok(())
}

fn room(answer: Outcome) -> Result<Room, Because> {
    match answer {
        Outcome::Room(room) => Ok(room),
        Outcome::NotDone(why) => Err(Because::Refused(why)),
        _ => Err(Because::Refused(Why::NotUnderstood)),
    }
}

fn code_there(answer: Outcome) -> Result<CodeThere, Because> {
    match answer {
        Outcome::Code(there) => Ok(*there),
        Outcome::NotDone(why) => Err(Because::Refused(why)),
        _ => Err(Because::Refused(Why::NotUnderstood)),
    }
}

fn have(answer: Outcome) -> Result<u64, Because> {
    match answer {
        Outcome::Followed(Followed::Have(have)) => Ok(have),
        Outcome::NotDone(why) => Err(Because::Refused(why)),
        _ => Err(Because::Refused(Why::NotUnderstood)),
    }
}
