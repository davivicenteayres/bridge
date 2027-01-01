use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use iroh::{Endpoint, RelayUrl, Watcher};
use serde::Serialize;
use tokio::sync::{Notify, watch};
use tokio::task::{Id, JoinError, JoinSet};
use tokio::time::{Instant, sleep_until};

use crate::about_you::AboutYou;
use crate::client::{Line, ServerError};
use crate::inside::{Inside, Word};
use crate::net::{Host, relay_config};
use crate::peers::MachineId;
use crate::post::{Post, Round, With};
use crate::roads::{Addresses, Bridges};
use crate::stirs;

const WHILE_ONE_WAITS: Duration = Duration::from_secs(3);
const WHILE_SEEN: Duration = Duration::from_secs(30);
pub(crate) const AT_REST: Duration = Duration::from_secs(60);
const LONGEST_REST: Duration = Duration::from_secs(5 * 60);
const QUICK_FOR: Duration = Duration::from_mins(2);
const MOST_HURRIES: u32 = 6;
const SHORTEST_REST: Duration = Duration::from_secs(1);
const FIRST_TRY_AGAIN: Duration = Duration::from_secs(5);
const LAST_TRY_AGAIN: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub wrong_clocks: BTreeSet<MachineId>,
    pub failed: Option<ServerError>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Answers {
    Ok,
    NoAnswer,
    Refused,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reach {
    pub server: Answers,
    pub wrong_clocks: BTreeSet<MachineId>,
}

impl State {
    pub fn reach(&self) -> Reach {
        Reach {
            server: match self.failed {
                None => Answers::Ok,
                Some(ServerError::NoAnswer) => Answers::NoAnswer,
                Some(_) => Answers::Refused,
            },
            wrong_clocks: self.wrong_clocks.clone(),
        }
    }
}

pub trait Settles: Clone + Send + Sync + 'static {
    fn is_open_with(&self, machine: MachineId) -> bool;
    fn settle(&self, machine: MachineId) -> impl Future<Output = ()> + Send;
}

pub struct Touch<L, S, H> {
    pub host: Arc<Host>,
    pub endpoint: Endpoint,
    pub relays: Vec<RelayUrl>,
    pub addresses: Addresses,
    pub bridges: Bridges,
    pub post: Post<L, S>,
    pub settles: Option<H>,
    pub entered: Arc<Notify>,
    pub watched: watch::Receiver<bool>,
    pub stirs: watch::Sender<u64>,
    pub is_relayed: bool,
    pub about: Option<Arc<AboutYou>>,
    pub inside: Option<Arc<Inside>>,
}

#[derive(Default)]
struct Aside {
    tasks: JoinSet<()>,
    running: BTreeMap<Id, Task>,
    meeting: BTreeSet<MachineId>,
    settling: BTreeMap<MachineId, Try>,
    telling: BTreeMap<MachineId, Try>,
    out: BTreeSet<MachineId>,
}

#[derive(Clone, Copy, Default)]
struct Try {
    is_running: bool,
    tries: u32,
    after: Option<Instant>,
}

#[derive(Clone, Copy)]
enum Task {
    Meeting(MachineId),
    Settling(MachineId),
    Telling(MachineId),
}

impl<L: Line, S: Fn(&str) -> Vec<u8>, H: Settles> Touch<L, S, H> {
    pub async fn keep(mut self, says: impl Fn(&State)) {
        let mut address = self.endpoint.watch_addr();
        let mut bridged = self.bridges.seen();
        let (mut last, mut failures) = (None, 0);
        let mut quick_until = Instant::now() + QUICK_FOR;
        let mut hurries = MOST_HURRIES;
        let entered = Arc::clone(&self.entered);
        let mut aside = Aside::default();
        let mut was_watched = false;
        let mut stirred = self.stirs.subscribe();
        loop {
            let _ = address.get();
            bridged.mark_unchanged();
            if *self.watched.borrow_and_update() && !was_watched {
                quick_until = Instant::now() + QUICK_FOR;
            }
            was_watched = *self.watched.borrow();
            let waiting = self.host.waiting().await;
            let (state, has_news) = self.once(&waiting, &mut aside, unix_millis()).await;
            if failures > 0 && state.as_ref().is_some_and(|it| it.failed.is_none()) {
                stirs::stir(&self.stirs);
                stirred.mark_unchanged();
            }
            failures = if state.as_ref().is_some_and(|it| it.failed.is_some()) {
                failures + 1
            } else {
                0
            };
            if let Some(state) = state
                && last.as_ref() != Some(&state)
            {
                says(&state);
                last = Some(state);
            }
            self.meet(&waiting, &mut aside);
            let begun = Instant::now();
            let is_quick = begun < quick_until && self.lacks_one();
            let one_waits = is_quick || !waiting.is_empty();
            let pause = pause(one_waits, has_news, failures, &mut hurries);
            let ends = begun
                + if was_watched && failures > 0 {
                    pause.min(WHILE_SEEN)
                } else {
                    pause
                };
            loop {
                self.settle(&mut aside);
                self.tell(&mut aside);
                let next = aside.next_try().map_or(ends, |next| next.min(ends));
                let may_ask = begun + SHORTEST_REST;
                tokio::select! {
                    () = sleep_until(next) => {}
                    Some(ended) = aside.tasks.join_next_with_id() => {
                        aside.ended(ended);
                        continue;
                    }
                    () = entered.notified() => {
                        self.post.starts_over();
                        quick_until = Instant::now() + QUICK_FOR;
                        hurries = MOST_HURRIES;
                        failures = 0;
                        break;
                    }
                    Ok(()) = self.watched.changed() => {
                        if *self.watched.borrow() {
                            break sleep_until(may_ask).await;
                        }
                    }
                    Ok(()) = stirred.changed() => {
                        quick_until = Instant::now() + QUICK_FOR;
                        failures = 0;
                        break sleep_until(may_ask).await;
                    }
                    Ok(_) = address.updated() => {
                        failures = 0;
                        break sleep_until(may_ask).await;
                    }
                    Ok(()) = bridged.changed() => {
                        aside.telling.values_mut().for_each(|it| it.after = None);
                        break sleep_until(may_ask).await;
                    }
                }
                if Instant::now() >= ends {
                    break;
                }
            }
        }
    }

    async fn once(
        &mut self,
        waiting: &BTreeSet<MachineId>,
        aside: &mut Aside,
        now: u64,
    ) -> (Option<State>, bool) {
        let mut bridges = self.bridges.all_machines();
        bridges.extend(waiting);
        aside.out = self.host.forgotten_by().await.into_iter().collect();
        let all = &bridges | &aside.out;
        self.addresses.keep_only(&all);
        aside
            .settling
            .retain(|machine, it| it.is_running || all.contains(machine));
        let login = self.about.as_ref().map(|it| it.login());
        let inside = self.inside.clone();
        let turn = inside.as_ref().map(|it| it.login());
        let round = if inside.as_ref().is_none_or(|it| it.asks_the_server()) {
            self.trade(&bridges, &aside.out, now).await
        } else {
            None
        };
        let word = round.as_ref().and_then(|it| it.word);
        if let (Some(Word::Ended), Some(about), Some(login)) = (word, &self.about, login) {
            about.account_is_gone(login);
        }
        if let Some((inside, turn)) = inside.zip(turn) {
            if let Some(word) = word {
                let account = round.as_ref().and_then(|it| it.account.clone());
                inside.heard(turn, word, account).await;
            }
            inside.keeps().await;
        }
        let may_relay = if self.bridges.is_closed() {
            Some(false)
        } else {
            round.as_ref().map_or(Some(false), |it| it.may_relay)
        };
        if let Some(may_relay) = may_relay {
            self.relayed(may_relay).await;
        }
        let Some(round) = round else {
            return (None, false);
        };
        for (machine, address) in round.arrived {
            self.addresses.put(machine, address);
            for tries in [&mut aside.settling, &mut aside.telling] {
                if let Some(it) = tries.get_mut(&machine) {
                    (it.tries, it.after) = (0, None);
                }
            }
        }
        self.addresses.were_searched(&bridges);
        let state = State {
            wrong_clocks: round.wrong_clocks,
            failed: round.failed,
        };
        (Some(state), round.has_news)
    }

    async fn relayed(&mut self, may_relay: bool) {
        if self.is_relayed == may_relay {
            return;
        }
        self.is_relayed = may_relay;
        for relay in &self.relays {
            if may_relay {
                let config = Arc::new(relay_config(relay));
                self.endpoint.insert_relay(relay.clone(), config).await;
            } else {
                self.endpoint.remove_relay(relay).await;
            }
        }
    }

    fn lacks_one(&self) -> bool {
        let mut bridges = self.bridges.machines().into_iter();
        bridges.any(|machine| !self.addresses.is_fresh(machine))
    }

    pub(crate) async fn trade(
        &mut self,
        bridges: &BTreeSet<MachineId>,
        out: &BTreeSet<MachineId>,
        now: u64,
    ) -> Option<Round> {
        let mail = self.host.mail().await;
        if bridges.is_empty() && out.is_empty() && mail.is_empty() {
            return None;
        }
        let who_controls = self.host.who_controls().await;
        let with = With {
            bridges,
            who_controls: &who_controls,
            out,
            mail: &mail,
        };
        let mut round = self.post.round(&with, &self.endpoint.addr(), now).await;
        for (from, text) in std::mem::take(&mut round.mail) {
            if self.host.reads_mail(from, &text).await {
                self.post.was_read(from, text).await;
            }
        }
        Some(round)
    }

    fn meet(&self, waiting: &BTreeSet<MachineId>, aside: &mut Aside) {
        if self.bridges.is_closed() {
            return;
        }
        for &machine in waiting {
            let Some(address) = self.addresses.of(machine) else {
                continue;
            };
            if !aside.meeting.insert(machine) {
                continue;
            }
            let (host, endpoint) = (Arc::clone(&self.host), self.endpoint.clone());
            let (relays, bridges) = (self.relays.clone(), self.bridges.clone());
            aside.run(Task::Meeting(machine), async move {
                let meets = host.go_meet(&endpoint, address, &relays);
                let _ = bridges.while_open(meets).await;
            });
        }
    }

    fn tell(&self, aside: &mut Aside) {
        if self.bridges.is_closed() {
            return;
        }
        let machines = &self.bridges.machines() | &aside.out;
        let telling = &mut aside.telling;
        telling.retain(|machine, it| it.is_running || machines.contains(machine));
        for machine in machines {
            let Some(address) = self.addresses.of(machine) else {
                continue;
            };
            let seen = aside.telling.get(&machine).copied().unwrap_or_default();
            let is_early = seen.after.is_some_and(|after| after > Instant::now());
            if seen.is_running || is_early {
                continue;
            }
            let is_shut = !aside.out.contains(&machine) && self.bridges.has_shut_us_out(machine);
            if !self.host.has_to_tell(machine) && !is_shut {
                aside.telling.remove(&machine);
                continue;
            }
            let running = Try {
                is_running: true,
                tries: seen.tries.saturating_add(1),
                after: None,
            };
            aside.telling.insert(machine, running);
            let (host, endpoint) = (Arc::clone(&self.host), self.endpoint.clone());
            let (relays, bridges) = (self.relays.clone(), self.bridges.clone());
            aside.run(Task::Telling(machine), async move {
                let tells = host.go_tell(&endpoint, address, &relays);
                let _ = bridges.while_open(tells).await;
            });
        }
    }

    fn settle(&self, aside: &mut Aside) {
        let Some(settles) = &self.settles else {
            return;
        };
        let mut within_reach = self.bridges.machines();
        within_reach.retain(|machine| self.addresses.of(*machine).is_some());
        let settling = &mut aside.settling;
        settling.retain(|machine, it| it.is_running || within_reach.contains(machine));
        for machine in within_reach {
            let seen = aside.settling.get(&machine).copied().unwrap_or_default();
            let is_early = seen.after.is_some_and(|after| after > Instant::now());
            if seen.is_running || is_early {
                continue;
            }
            if !settles.is_open_with(machine) {
                aside.settling.remove(&machine);
                continue;
            }
            let running = Try {
                is_running: true,
                tries: seen.tries.saturating_add(1),
                after: None,
            };
            aside.settling.insert(machine, running);
            let settles = settles.clone();
            aside.run(Task::Settling(machine), async move {
                settles.settle(machine).await;
            });
        }
    }
}

impl Aside {
    fn run(&mut self, task: Task, work: impl Future<Output = ()> + Send + 'static) {
        let id = self.tasks.spawn(work).id();
        self.running.insert(id, task);
    }

    fn ended(&mut self, ended: Result<(Id, ()), JoinError>) {
        let id = ended.map_or_else(|why| why.id(), |(id, ())| id);
        match self.running.remove(&id) {
            Some(Task::Meeting(machine)) => {
                self.meeting.remove(&machine);
            }
            Some(Task::Settling(machine)) => rests(&mut self.settling, machine),
            Some(Task::Telling(machine)) => rests(&mut self.telling, machine),
            None => {}
        }
    }

    fn next_try(&self) -> Option<Instant> {
        {
            let all = self.settling.values().chain(self.telling.values());
            all.filter_map(|it| it.after).min()
        }
    }
}

fn rests(tries: &mut BTreeMap<MachineId, Try>, machine: MachineId) {
    if let Some(it) = tries.get_mut(&machine) {
        it.is_running = false;
        it.after = Some(Instant::now() + between(it.tries));
    }
}

fn between(tries: u32) -> Duration {
    let longer = FIRST_TRY_AGAIN.saturating_mul(1 << tries.saturating_sub(1).min(10));
    longer.min(LAST_TRY_AGAIN)
}

fn pause(one_waits: bool, has_news: bool, failures: u32, hurries: &mut u32) -> Duration {
    if one_waits && has_news && failures == 0 && *hurries > 0 {
        *hurries -= 1;
        return SHORTEST_REST;
    }
    rest(one_waits, failures)
}

fn rest(one_waits: bool, failures: u32) -> Duration {
    let usual = if one_waits { WHILE_ONE_WAITS } else { AT_REST };
    if failures == 0 {
        return usual;
    }
    let doubled = failures.saturating_sub(u32::from(one_waits)).min(10);
    let longer = WHILE_ONE_WAITS.saturating_mul(1 << doubled);
    longer.min(if one_waits { AT_REST } else { LONGEST_REST })
}

fn unix_millis() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |it| u64::try_from(it.as_millis()).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_hurries_only_after_something_new_and_only_a_few_times() {
        let mut hurries = MOST_HURRIES;
        for (one_waits, has_news, failures) in [(true, false, 0), (false, true, 0), (true, true, 1)]
        {
            let paused = pause(one_waits, has_news, failures, &mut hurries);
            assert_eq!(paused, rest(one_waits, failures));
        }
        let mut next = || pause(true, true, 0, &mut hurries);
        for _ in 0..MOST_HURRIES {
            assert_eq!(next(), SHORTEST_REST);
        }
        assert_eq!(next(), WHILE_ONE_WAITS);
    }

    #[test]
    fn it_asks_less_when_the_server_does_not_answer() {
        let seconds = |one_waits, failures| rest(one_waits, failures).as_secs();
        let waiting: Vec<u64> = (0..7).map(|it| seconds(true, it)).collect();
        assert_eq!(waiting, [3, 3, 6, 12, 24, 48, 60]);
        assert_eq!((seconds(false, 0), seconds(false, 1)), (60, 6));
        assert_eq!(seconds(false, u32::MAX), 300);
        let tries = [1, 2, 3, 8, u32::MAX].map(|it| between(it).as_secs());
        assert_eq!(tries, [5, 10, 20, 600, 600]);
    }
}
