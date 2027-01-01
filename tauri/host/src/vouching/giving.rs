use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use iroh::{Endpoint, RelayUrl};
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep, sleep_until};

use super::going::GoesWith;
use super::{Landed, NotVouched, Of, Petitions, Signature, Verdict, VouchAsked};
use crate::account::{Done, Why};
use crate::confirm::Role;
use crate::join::{Failure, LASTS_SECONDS, Proof};
use crate::joining::JoinKeys;
use crate::kept;
use crate::link::ToBridge;
use crate::net::{CallError, Caller};
use crate::peers::MachineId;
use crate::roads::{Addresses, Bridges};
use crate::roster::{Roster, TRIES_A_DAY};
use crate::signing::NoYes;

const IN_FRONT: Duration = Duration::from_secs(3);
const IN_SIGHT: Duration = Duration::from_secs(10);
const LONGEST_REST: Duration = Duration::from_secs(30);
const TRIES: &str = "vouch-tries.json";
const DAY_SECONDS: u64 = 24 * 60 * 60;
const SAYS_AGAIN: usize = 3;

type Clock = Box<dyn Fn() -> u64 + Send + Sync>;
type Tries = BTreeMap<MachineId, Vec<u64>>;

pub struct ToVouch<'a> {
    pub by: MachineId,
    pub proof: &'a Proof,
    pub text: &'a str,
}

struct Known {
    on: MachineId,
    of: Of,
    proof: Proof,
    until: u64,
    is_answered: bool,
}

#[derive(Default)]
struct State {
    known: BTreeMap<u64, Known>,
    over: BTreeMap<Of, u64>,
    last: u64,
}

pub struct Ways {
    pub endpoint: Endpoint,
    pub relays: Vec<RelayUrl>,
    pub addresses: Addresses,
    pub bridges: Bridges,
}

pub struct Vouches<K> {
    pub ways: Ways,
    pub list: Arc<Mutex<Roster<K>>>,
    pub goes_with: Arc<GoesWith>,
    folder: PathBuf,
    now: Clock,
    tries: Mutex<Tries>,
    state: Mutex<State>,
    changed: watch::Sender<()>,
}

#[derive(Default)]
struct Plan {
    line: Option<Caller>,
    is_running: bool,
    failures: u32,
    next: Option<Instant>,
}

struct Asked {
    machine: MachineId,
    line: Option<Caller>,
    said: Result<Petitions, CallError>,
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

fn pace(is_watched: bool, is_in_sight: bool) -> Option<Duration> {
    match (is_watched, is_in_sight) {
        (true, _) => Some(IN_FRONT),
        (false, true) => Some(IN_SIGHT),
        (false, false) => None,
    }
}

fn rest(pace: Duration, failures: u32) -> Duration {
    let longer = pace.saturating_mul(1 << failures.min(4));
    longer.min(LONGEST_REST.max(pace))
}

impl Ways {
    async fn line(&self, machine: MachineId) -> Result<Caller, CallError> {
        let known = self.bridges.of(machine).zip(self.addresses.of(machine));
        let (bridged, address) = known.ok_or(CallError::Unreachable)?;
        let met = self
            .bridges
            .meet(&self.endpoint, address, &self.relays, &bridged);
        let met = self.bridges.while_open(met).await;
        let met = met.unwrap_or(Err(CallError::Closed(None)));
        if matches!(met, Err(CallError::Forgotten)) {
            self.bridges.shut_us_out(machine);
        }
        met
    }

    fn those_that_receive(&self) -> BTreeSet<MachineId> {
        let mut machines = self.bridges.machines();
        machines.retain(|it| {
            let there = self.bridges.of(*it).map(|it| it.there);
            there == Some(Role::Receives) && self.addresses.of(*it).is_some()
        });
        machines
    }
}

impl<K: JoinKeys + Send + 'static> Vouches<K> {
    pub fn new(
        ways: Ways,
        list: Arc<Mutex<Roster<K>>>,
        goes_with: Arc<GoesWith>,
        folder: &Path,
        now: Clock,
    ) -> Arc<Self> {
        Arc::new(Self {
            ways,
            list,
            goes_with,
            folder: folder.to_owned(),
            now,
            tries: Mutex::new(kept::read(folder, TRIES).unwrap_or_default()),
            state: Mutex::default(),
            changed: watch::Sender::default(),
        })
    }

    pub async fn keep(
        self: Arc<Self>,
        mut watched: watch::Receiver<bool>,
        mut in_sight: watch::Receiver<bool>,
        tells: impl Fn(ToBridge),
    ) {
        let (mut bridged, mut found) = (self.ways.bridges.seen(), self.ways.addresses.seen());
        let mut changed = self.changed.subscribe();
        let mut plans: BTreeMap<MachineId, Plan> = BTreeMap::new();
        let mut going: JoinSet<Asked> = JoinSet::new();
        let (mut told, mut last_pace) = (Vec::new(), None);
        loop {
            bridged.mark_unchanged();
            found.mark_unchanged();
            changed.mark_unchanged();
            self.tell(&mut told, &tells);
            let pace = pace(*watched.borrow_and_update(), *in_sight.borrow_and_update());
            let machines = self.ways.those_that_receive();
            plans.retain(|machine, _| machines.contains(machine));
            if pace != last_pace {
                for plan in plans.values_mut() {
                    plan.next = None;
                }
                last_pace = pace;
            }
            if pace.is_none() {
                going = JoinSet::new();
                plans.clear();
            }
            let mut next = self.next_end();
            if pace.is_some() {
                for machine in machines {
                    let plan = plans.entry(machine).or_default();
                    if plan.is_running {
                        continue;
                    }
                    if let Some(at) = plan.next.filter(|at| *at > Instant::now()) {
                        next = Some(next.map_or(at, |it| it.min(at)));
                        continue;
                    }
                    plan.is_running = true;
                    let (vouches, line) = (Arc::clone(&self), plan.line.take());
                    going.spawn(async move { vouches.asks(machine, line).await });
                }
            }
            tokio::select! {
                Ok(()) = watched.changed() => {}
                Ok(()) = in_sight.changed() => {}
                Ok(()) = bridged.changed() => {}
                Ok(()) = found.changed() => {}
                Ok(()) = changed.changed() => {}
                Some(Ok(Asked { machine, line, said })) = going.join_next() => {
                    if let Some(plan) = plans.get_mut(&machine) {
                        plan.is_running = false;
                        plan.failures = if said.is_ok() { 0 } else { plan.failures + 1 };
                        plan.line = line;
                        let pace = pace.unwrap_or(IN_SIGHT);
                        plan.next = Some(Instant::now() + rest(pace, plan.failures));
                    }
                }
                () = sleep_until(next.unwrap_or_else(Instant::now)), if next.is_some() => {}
                else => return,
            }
        }
    }

    async fn asks(self: Arc<Self>, machine: MachineId, line: Option<Caller>) -> Asked {
        let line = match line {
            Some(line) => Ok(line),
            None => self.ways.line(machine).await,
        };
        let line = match line {
            Ok(line) => line,
            Err(why) => {
                return Asked {
                    machine,
                    line: None,
                    said: Err(why),
                };
            }
        };
        let said = self.ways.bridges.while_open(line.petitions()).await;
        let said = said.unwrap_or(Err(CallError::Closed(None)));
        if let Ok(all) = &said {
            self.goes_with.heard(machine, &all.leave_with_you);
            if let Some(of) = self.heard(machine, all) {
                let none_left = Verdict::No(NotVouched::TooManyTries);
                let _ = line.vouch(of, none_left).await;
            }
        }
        Asked {
            machine,
            line: said.is_ok().then_some(line),
            said,
        }
    }

    pub(crate) fn heard(&self, on: MachineId, all: &Petitions) -> Option<Of> {
        let now = (self.now)();
        let open = all.open.as_ref().filter(|it| it.seconds_left > 0);
        let open = open.and_then(|it| Some((it, it.proof.read()?)));
        let open = open.filter(|(it, proof)| {
            proof.check().is_ok()
                && proof.transcript() == Ok(it.of.0)
                && proof.ours.card.identity == on
        });
        let has_tries = self.has_tries(on, now);
        let mut state = held(&self.state);
        state.over.retain(|_, until| *until > now);
        let answered: BTreeSet<Of> = all.answered.iter().map(|it| it.of).collect();
        let is_open = |of: &Of| has_tries && open.as_ref().is_some_and(|(it, _)| it.of == *of);
        for known in state.known.values_mut().filter(|it| it.on == on) {
            known.is_answered |= answered.contains(&known.of);
        }
        state
            .known
            .retain(|_, it| it.on != on || it.is_answered || is_open(&it.of));
        if let Some((it, proof)) = &open {
            let is_known = state.known.values().any(|known| known.of == it.of);
            if !has_tries {
                return Some(it.of);
            }
            if !is_known && !state.over.contains_key(&it.of) {
                state.last += 1;
                let request = state.last;
                let known = Known {
                    on,
                    of: it.of,
                    proof: proof.clone(),
                    until: now + it.seconds_left.min(LASTS_SECONDS),
                    is_answered: false,
                };
                state.known.insert(request, known);
            }
        }
        None
    }

    fn next_end(&self) -> Option<Instant> {
        let now = (self.now)();
        let state = held(&self.state);
        let first = state.known.values().map(|it| it.until).min()?;
        Some(Instant::now() + Duration::from_secs(first.saturating_sub(now).max(1)))
    }

    fn tell(&self, told: &mut Vec<(u64, bool)>, tells: &impl Fn(ToBridge)) {
        let now = (self.now)();
        let machines = self.ways.bridges.all_machines();
        let mut state = held(&self.state);
        state.known.retain(|_, it| it.until > now);
        let all = state.known.iter().map(|(&request, it)| VouchAsked {
            request,
            on: it.on,
            seconds_left: it.until - now,
            joins: Some(it.proof.machine()).filter(|it| machines.contains(it)),
            answered: it.is_answered,
        });
        let all: Vec<_> = all.collect();
        drop(state);
        let seen: Vec<_> = all.iter().map(|it| (it.request, it.answered)).collect();
        if *told != seen {
            *told = seen;
            tells(ToBridge::VouchAsked(all));
        }
    }

    pub async fn give(&self, request: u64, typed: Option<&str>, errand: u64) -> Done {
        let (on, of, proof) = {
            let state = held(&self.state);
            let known = state.known.get(&request);
            match known.filter(|it| it.until > (self.now)()) {
                None => return Done::NotDone(Why::NotThere),
                Some(it) if it.is_answered => return Done::NotDone(Why::AnsweredElsewhere),
                Some(it) => (it.on, it.of, it.proof.clone()),
            }
        };
        if !self.count_a_try(on) {
            let none_left = Verdict::No(NotVouched::TooManyTries);
            let _ = self.says(on, of, &none_left).await;
            self.is_over(request);
            return Done::NotDone(Why::TooManyTries);
        }
        let (verdict, taken) = match typed {
            None => (Verdict::No(NotVouched::SaidNo), Done::GivenUp),
            Some(typed) => match self.signs(on, &proof, typed, errand).await {
                Ok(signature) => (Verdict::Yes(signature), Done::Vouched),
                Err(Why::WrongNumber) => (
                    Verdict::No(NotVouched::WrongNumber),
                    Done::NotDone(Why::WrongNumber),
                ),
                Err(why) => return Done::NotDone(why),
            },
        };
        let Some(landed) = self.says(on, of, &verdict).await else {
            return Done::NotDone(Why::NoAnswer);
        };
        self.is_over(request);
        match landed {
            Landed::Taken => taken,
            Landed::Elsewhere => Done::NotDone(Why::AnsweredElsewhere),
            Landed::NotThere => Done::NotDone(Why::NotThere),
            Landed::Refused => Done::NotDone(Why::Failed),
        }
    }

    async fn signs(
        &self,
        on: MachineId,
        proof: &Proof,
        typed: &str,
        errand: u64,
    ) -> Result<Signature, Why> {
        let bridged = self.ways.bridges.of(on).ok_or(Why::NotThere)?;
        let (keys, text) = {
            let list = held(&self.list);
            (list.keys().clone(), list.vouch_text(proof, on, typed))
        };
        let text = text.map_err(|why| match why {
            Failure::WrongNumber => Why::WrongNumber,
            _ => Why::Failed,
        })?;
        let what = ToVouch {
            by: keys.identity(),
            proof,
            text: &text,
        };
        let keys = keys.asked_in(Some(errand));
        let signature = keys.vouch(&bridged.name, &what).await;
        signature.map(Signature).map_err(|why| match why {
            NoYes::SaidNo => Why::NotAccepted,
            NoYes::Failed => Why::Failed,
        })
    }

    async fn says(&self, on: MachineId, of: Of, verdict: &Verdict) -> Option<Landed> {
        for again in 0..SAYS_AGAIN {
            if again > 0 {
                sleep(Duration::from_secs(1)).await;
            }
            let Ok(line) = self.ways.line(on).await else {
                continue;
            };
            let said = self
                .ways
                .bridges
                .while_open(line.vouch(of, verdict.clone()));
            if let Some(Ok(landed)) = said.await {
                return Some(landed);
            }
        }
        None
    }

    fn is_over(&self, request: u64) {
        let mut state = held(&self.state);
        if let Some(known) = state.known.remove(&request) {
            state.over.insert(known.of, known.until);
        }
        drop(state);
        self.changed.send_replace(());
    }

    fn has_tries(&self, on: MachineId, now: u64) -> bool {
        let tries = held(&self.tries);
        let tries = tries.get(&on).into_iter().flatten();
        tries.filter(|at| is_of_the_day(**at, now)).count() < TRIES_A_DAY
    }

    fn count_a_try(&self, on: MachineId) -> bool {
        let now = (self.now)();
        if !self.has_tries(on, now) {
            return false;
        }
        let mut tries = held(&self.tries);
        for all in tries.values_mut() {
            all.retain(|at| is_of_the_day(*at, now));
        }
        tries.retain(|machine, all| *machine == on || !all.is_empty());
        tries.entry(on).or_default().push(now);
        if let Ok(bytes) = serde_json::to_vec(&*tries) {
            let _ = kept::write(&self.folder, TRIES, &bytes);
        }
        true
    }
}

const fn is_of_the_day(at: u64, now: u64) -> bool {
    now.saturating_sub(at) < DAY_SECONDS
}
