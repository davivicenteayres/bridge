use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use iroh::{Endpoint, EndpointAddr, RelayUrl};
use serde::Serialize;
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep_until, timeout};

use crate::about_you::Dated;
use crate::link::ToBridge;
use crate::net::{CallError, Caller, Host};
use crate::peers::MachineId;
use crate::roads::{Addresses, Bridged, Bridges};

const EVERY: Duration = Duration::from_mins(1);
const SHARES_IN: Duration = Duration::from_secs(10);
const LONGEST: Duration = Duration::from_mins(10);
const QUICK: Duration = Duration::from_secs(10);
const QUICK_FOR: Duration = Duration::from_mins(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum How {
    Direct,
    Internet,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Path {
    pub machine: MachineId,
    pub how: How,
    pub last_seen: Option<u64>,
}

pub struct Visits {
    pub host: Arc<Host>,
    pub endpoint: Endpoint,
    pub relays: Vec<RelayUrl>,
    pub addresses: Addresses,
    pub bridges: Bridges,
    pub watched: watch::Receiver<bool>,
    pub person_asks: watch::Receiver<usize>,
    pub stirred: watch::Receiver<u64>,
}

#[derive(Default)]
struct Plan {
    is_running: bool,
    failures: u32,
    next: Option<Instant>,
    address: Option<EndpointAddr>,
    told: Option<Path>,
    seen: Option<u64>,
    quick_until: Option<Instant>,
}

impl Plan {
    const fn is_due_now(&mut self) {
        (self.failures, self.next) = (0, None);
    }

    fn stirs(&mut self, now: Instant) {
        self.is_running = false;
        self.quick_until = Some(now + QUICK_FOR);
        self.is_due_now();
    }

    fn ended(&mut self, how: How, now: Instant) {
        self.is_running = false;
        self.failures = if how == How::None {
            self.failures.saturating_add(1)
        } else {
            0
        };
        let is_quick = self.quick_until.is_some_and(|until| now < until);
        let rests = if how == How::None && is_quick {
            QUICK
        } else {
            rest(self.failures)
        };
        self.next = Some(now + rests);
    }
}

#[cfg(all(target_os = "linux", debug_assertions))]
fn is_told_it_was_long() -> bool {
    std::env::var_os("KB_TEST_LONG_GONE").is_some()
}

#[cfg(not(all(target_os = "linux", debug_assertions)))]
const fn is_told_it_was_long() -> bool {
    false
}

fn rest(failures: u32) -> Duration {
    if failures > 0 && is_told_it_was_long() {
        return LONGEST;
    }
    let longer = EVERY.saturating_mul(1 << failures.saturating_sub(1).min(10));
    longer.min(LONGEST)
}

impl Visits {
    pub async fn keep(mut self, tells: impl Fn(ToBridge)) {
        let (mut bridged, mut found) = (self.bridges.seen(), self.addresses.seen());
        let mut sighted = self.host.sightings();
        let mut plans: BTreeMap<MachineId, Plan> = BTreeMap::new();
        let mut going = JoinSet::new();
        let mut was_watched = false;
        loop {
            bridged.mark_unchanged();
            found.mark_unchanged();
            sighted.mark_unchanged();
            let is_watched = *self.watched.borrow_and_update();
            let is_free = *self.person_asks.borrow_and_update() == 0;
            let machines = self.bridges.machines();
            if self.bridges.is_closed() {
                going = JoinSet::new();
                for (machine, plan) in &mut plans {
                    if plan.told.is_some() && self.bridges.all_machines().contains(machine) {
                        self.tell(*machine, How::None, plan, &tells);
                    }
                }
            }
            plans.retain(|machine, _| machines.contains(machine));
            if is_watched && !was_watched {
                plans.values_mut().for_each(Plan::is_due_now);
            }
            was_watched = is_watched;
            let mut next = None;
            if is_watched && is_free {
                for machine in machines {
                    let plan = plans.entry(machine).or_default();
                    let wakes = self.look(machine, plan, &mut going, &tells);
                    next = wakes.into_iter().chain(next).min();
                }
            } else {
                going = JoinSet::new();
                plans.values_mut().for_each(|it| it.is_running = false);
            }
            tokio::select! {
                Ok(()) = self.watched.changed() => {}
                Ok(()) = self.person_asks.changed() => {}
                Ok(()) = self.stirred.changed() => {
                    going = JoinSet::new();
                    for plan in plans.values_mut() {
                        plan.stirs(Instant::now());
                    }
                }
                Ok(()) = bridged.changed() => {}
                Ok(()) = found.changed() => {}
                Ok(()) = sighted.changed() => {}
                Some(ended) = going.join_next() => {
                    if let Ok((machine, how)) = ended
                        && let Some(plan) = plans.get_mut(&machine)
                    {
                        plan.ended(how, Instant::now());
                        self.tell(machine, how, plan, &tells);
                    }
                }
                () = sleep_until(next.unwrap_or_else(Instant::now)), if next.is_some() => {}
                else => return,
            }
        }
    }

    fn look(
        &self,
        machine: MachineId,
        plan: &mut Plan,
        going: &mut JoinSet<(MachineId, How)>,
        tells: &impl Fn(ToBridge),
    ) -> Option<Instant> {
        let address = self.addresses.of(machine);
        if plan.address != address {
            plan.address.clone_from(&address);
            plan.is_due_now();
        }
        let seen = self.host.last_seen(machine);
        let is_lost = plan.told.is_some_and(|told| told.how == How::None);
        if std::mem::replace(&mut plan.seen, seen) != seen && is_lost {
            plan.is_due_now();
        }
        if plan.is_running {
            return None;
        }
        let Some((address, bridged)) = address.zip(self.bridges.of(machine)) else {
            if self.addresses.was_searched(machine) {
                self.tell(machine, How::None, plan, tells);
            }
            return None;
        };
        if let Some(next) = plan.next.filter(|next| *next > Instant::now()) {
            return Some(next);
        }
        plan.is_running = true;
        let (host, bridges) = (Arc::clone(&self.host), self.bridges.clone());
        let (endpoint, relays) = (self.endpoint.clone(), self.relays.clone());
        going.spawn(async move {
            let visited = visit(&host, &endpoint, address, &relays, (&bridges, &bridged));
            let visited = bridges.while_open(visited).await;
            let visited = visited.unwrap_or(Err(CallError::Closed(None)));
            if visited == Err(CallError::Forgotten) {
                bridges.shut_us_out(machine);
            }
            (machine, visited.unwrap_or(How::None))
        });
        None
    }

    fn tell(&self, machine: MachineId, how: How, plan: &mut Plan, tells: &impl Fn(ToBridge)) {
        let path = Path {
            machine,
            how,
            last_seen: self.host.last_seen(machine),
        };
        let is_the_same = plan.told.is_some_and(|told| {
            told.how == how && (how != How::None || told.last_seen == path.last_seen)
        });
        if !is_the_same {
            plan.told = Some(path);
            tells(ToBridge::Path(path));
        }
    }
}

async fn visit(
    host: &Arc<Host>,
    endpoint: &Endpoint,
    address: EndpointAddr,
    relays: &[RelayUrl],
    (bridges, bridged): (&Bridges, &Bridged),
) -> Result<How, CallError> {
    let machine = MachineId::new(*address.id.as_bytes());
    let line = bridges.meet(endpoint, address, relays, bridged).await?;
    host.saw(machine);
    let called = line.who_are_you().await?;
    host.is_called(machine, called).await;
    let is_direct = line.is_direct().await;
    drop(timeout(SHARES_IN, share(host, &line, machine)).await);
    if host.is_controlled_by(machine).await
        && let Ok(Ok(names)) = timeout(SHARES_IN, line.your_names()).await
    {
        host.told_names().hears(machine, names);
    }
    Ok(if is_direct {
        How::Direct
    } else {
        How::Internet
    })
}

async fn share(host: &Arc<Host>, line: &Caller, machine: MachineId) {
    let Some(about) = host.about_you_with(machine).await else {
        return;
    };
    let login = about.login();
    let Ok(told) = line.about_you().await else {
        return;
    };
    about.take(login, &told, None);
    let Some(Dated { stamp, what: has }) = about.wants(&told) else {
        return;
    };
    let what = if has {
        match line.photo_of_you(stamp).await {
            Ok(photo) => Some(photo),
            Err(_) => return,
        }
    } else {
        None
    };
    about.take(login, &told, Some(Dated { stamp, what }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_that_does_not_answer_is_visited_less_and_less() {
        let mut plan = Plan::default();
        let now = Instant::now();
        let mut waits = Vec::new();
        for _ in 0..6 {
            plan.ended(How::None, now);
            waits.push((plan.next.unwrap() - now).as_secs() / 60);
        }
        assert_eq!(waits, [1, 2, 4, 8, 10, 10]);
        plan.ended(How::Internet, now);
        assert_eq!(plan.next, Some(now + EVERY));
        plan.is_due_now();
        assert_eq!(plan.next, None);
        for _ in 0..6 {
            plan.ended(How::None, now);
        }
        plan.is_running = true;
        plan.stirs(now);
        assert_eq!((plan.is_running, plan.next), (false, None));
        for (later, rests) in [(0, 10), (119, 10), (120, 240)] {
            let later = now + Duration::from_secs(later);
            plan.ended(How::None, later);
            assert_eq!(plan.next, Some(later + Duration::from_secs(rests)));
        }
    }
}
