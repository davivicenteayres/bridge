use std::collections::BTreeSet;
use std::ops::Deref;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::{Mutex as Turn, oneshot};
use tokio::time::Instant;

use crate::account::{Done, Signs, Why, not_done, unless};
use crate::client::{Line, Meet, Server, Short};
use crate::errands::News;
use crate::inside::{Inside, Standing};
use crate::join::{Failure, LASTS_SECONDS, Proof};
use crate::joining::{JoinError, JoinKeys, Meeting, Person, join};
use crate::peers::MachineId;
use crate::roster::{Roster, RosterError, Vouch};
use crate::vouching::{Doorbell, NotVouched, Ringing};

#[cfg(test)]
mod tests;

pub type Expects = Box<dyn Fn(MachineId) + Send + Sync>;
pub type IsMoving = Box<dyn Fn(MachineId) -> bool + Send + Sync>;
pub type Now = fn() -> u64;

pub struct Joins<L, B> {
    pub server: Server<L, Signs>,
    pub list: B,
    pub expects: Expects,
    pub inside: Option<Arc<Inside>>,
    pub is_moving: IsMoving,
    pub now: Now,
    pub one: Turn<()>,
    pub bell: Doorbell,
}

pub struct Asked<N> {
    pub errand: u64,
    pub news: N,
    pub typed: Option<oneshot::Receiver<String>>,
}

struct Typist<'a, N, F> {
    may_join: F,
    asked: &'a Asked<N>,
    typed: Mutex<Option<oneshot::Receiver<String>>>,
    with: Short,
    until: Instant,
    has_accepted: &'a AtomicBool,
    bell: &'a Doorbell,
    rings: Turn<Option<Ringing>>,
}

impl<N, F> Person for Typist<'_, N, F>
where
    N: Fn(News),
    F: Fn(MachineId) -> Result<(), JoinError>,
{
    fn errand(&self) -> Option<u64> {
        Some(self.asked.errand)
    }

    async fn type_the_other_number(&self, shown_here: &str) -> Option<String> {
        let typed = self
            .typed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()?;
        let left = self.until.saturating_duration_since(Instant::now());
        (self.asked.news)(News::Met {
            number: shown_here.to_owned(),
            seconds_left: left.as_secs(),
            with: self.with,
        });
        typed.await.ok()
    }

    fn asks_for_a_vouch(&self, proof: &Proof, by: &BTreeSet<MachineId>, until: u64) {
        if let Ok(mut rings) = self.rings.try_lock() {
            *rings = self.bell.ring(proof, by.clone(), until);
        }
        self.waits_for_a_vouch(by.clone());
    }

    async fn vouched(&self) -> Result<Vouch, NotVouched> {
        match self.rings.lock().await.as_mut() {
            Some(rings) => rings.answer().await,
            None => Err(NotVouched::Failed),
        }
    }

    fn is_vouched(&self) {
        self.has_accepted.store(true, Ordering::Relaxed);
        if let Ok(mut rings) = self.rings.try_lock()
            && let Some(rings) = rings.as_mut()
        {
            rings.is_answered();
        }
    }

    fn waits_for_a_vouch(&self, by: BTreeSet<MachineId>) {
        self.has_accepted.store(false, Ordering::Relaxed);
        let left = self.until.saturating_duration_since(Instant::now());
        (self.asked.news)(News::WaitsForAVouch {
            seconds_left: left.as_secs(),
            by: by.into_iter().collect(),
        });
    }

    fn may_join(&self, machine: MachineId) -> Result<(), JoinError> {
        (self.may_join)(machine)
    }

    fn accepts(&self) {
        self.has_accepted.store(true, Ordering::Relaxed);
        (self.asked.news)(News::WaitsForTheirYes);
    }
}

impl<L: Line, K: JoinKeys, B: Deref<Target = Mutex<Roster<K>>>> Joins<L, B> {
    pub async fn join(
        &self,
        mut asked: Asked<impl Fn(News)>,
        is_given_up: impl Fn() -> bool,
    ) -> Done {
        let Some(_one) = unless(&is_given_up, self.one.lock()).await else {
            return Done::GivenUp;
        };
        if let Some(inside) = &self.inside {
            inside.keeps().await;
            if inside.is_of_another_account() {
                return Done::NotDone(Why::AnotherAccount);
            }
        }
        let role = {
            let list = self.list.lock().unwrap_or_else(PoisonError::into_inner);
            if let Err(why) = list.can_join() {
                return Done::NotDone(of_list(why));
            }
            list.role()
        };
        let has_accepted = AtomicBool::new(false);
        let typed = asked.typed.take();
        let whole = async {
            let waits = || (asked.news)(News::WaitsForOther);
            let (session, side, with) = match self.server.meet(role, waits).await {
                Ok(Meet::Met {
                    session,
                    side,
                    with,
                }) => (session, side, with),
                Ok(Meet::TwoOthers(_)) => return Err(Done::NotDone(Why::TwoOthers)),
                Err(why) => return Err(not_done(why)),
            };
            let may_join = |machine| {
                if (self.is_moving)(machine) {
                    return Err(JoinError::Moving);
                }
                let standing = self.inside.as_ref().map(|it| it.standing());
                match standing {
                    Some(Standing::Cut | Standing::AnotherAccount) => Err(JoinError::NoAccount),
                    _ => {
                        let list = self.list.lock().unwrap_or_else(PoisonError::into_inner);
                        let mut may_vouch = list.controllers();
                        may_vouch.remove(&machine);
                        if may_vouch.is_empty() && list.needs_a_vouch(machine, (self.now)()) {
                            return Err(RosterError::NeedsAVouch.into());
                        }
                        Ok(())
                    }
                }
            };
            let person = Typist {
                may_join,
                asked: &asked,
                typed: Mutex::new(typed),
                with,
                until: Instant::now() + Duration::from_secs(LASTS_SECONDS),
                has_accepted: &has_accepted,
                bell: &self.bell,
                rings: Turn::default(),
            };
            let meeting = Meeting {
                session,
                side,
                person: &person,
                now: &self.now,
            };
            let joined = join(&self.list, &mut self.server.wire(), &meeting).await;
            joined.map_err(|why| Done::NotDone(why_of(why)))
        };
        let why = match unless(is_given_up, whole).await {
            Some(Ok(machine)) => {
                (self.expects)(machine);
                return Done::Joined { machine };
            }
            Some(Err(why)) => why,
            None => Done::GivenUp,
        };
        let _ = self.server.give_up().await;
        if has_accepted.load(Ordering::Relaxed) {
            return Done::NotDone(Why::Incomplete);
        }
        why
    }
}

const fn why_of(why: JoinError) -> Why {
    match why {
        JoinError::Exchange(Failure::Expired) => Why::Expired,
        JoinError::Exchange(Failure::WrongNumber) => Why::WrongNumber,
        JoinError::Exchange(Failure::NobodyControls) => Why::OnlyReceives,
        JoinError::Exchange(_) | JoinError::NotUnderstood | JoinError::BoxFailed => Why::Failed,
        JoinError::List(why) => of_list(why),
        JoinError::Cut => Why::OtherStopped,
        JoinError::NoKey | JoinError::NoOrderKey => Why::NoKey,
        JoinError::NotAccepted => Why::NotAccepted,
        JoinError::Moving => Why::Moving,
        JoinError::NoAccount => Why::NotInAnAccount,
        JoinError::NotVouched(NotVouched::SaidNo) => Why::NotVouched,
        JoinError::NotVouched(NotVouched::WrongNumber) => Why::WrongNumberThere,
        JoinError::NotVouched(NotVouched::TooManyTries) => Why::TooManyTries,
        JoinError::NotVouched(NotVouched::Failed) => Why::Failed,
    }
}

pub(crate) const fn of_list(why: RosterError) -> Why {
    match why {
        RosterError::AlreadyJoining => Why::Busy,
        RosterError::Forgotten => Why::ForgottenHere,
        RosterError::Moving => Why::Moving,
        RosterError::NotThere => Why::NotThere,
        RosterError::CouldNotAsk | RosterError::CouldNotSign => Why::NoKey,
        RosterError::NeedsAVouch => Why::NeedsAVouch,
        RosterError::TooManyTries => Why::TooManyTries,
        _ => Why::Failed,
    }
}
