use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use iroh::{Endpoint, RelayUrl, Watcher};
use tokio::task::JoinSet;
use tokio::time::sleep;

use crate::client::{Line, ServerError};
use crate::net::Host;
use crate::peers::MachineId;
use crate::post::Post;
use crate::roads::{Addresses, Bridges};

const WHILE_ONE_WAITS: Duration = Duration::from_secs(3);
const AT_REST: Duration = Duration::from_secs(60);
const LONGEST_REST: Duration = Duration::from_secs(5 * 60);
const SHORTEST_REST: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub wrong_clocks: BTreeSet<MachineId>,
    pub failed: Option<ServerError>,
}

pub struct Touch<L, S> {
    pub host: Arc<Host>,
    pub endpoint: Endpoint,
    pub relays: Vec<RelayUrl>,
    pub addresses: Addresses,
    pub bridges: Bridges,
    pub post: Post<L, S>,
}

impl<L: Line, S: Fn(&str) -> Vec<u8>> Touch<L, S> {
    pub async fn keep(mut self, in_reach: impl Fn(MachineId), says: impl Fn(&State)) {
        let mut address = self.endpoint.watch_addr();
        let mut bridged = self.bridges.seen();
        let (mut last, mut failures) = (State::default(), 0);
        loop {
            let _ = address.get();
            bridged.mark_unchanged();
            let (state, reached) = self.once(unix_millis()).await;
            reached.into_iter().for_each(&in_reach);
            failures = if state.failed.is_some() {
                failures + 1
            } else {
                0
            };
            if state != last {
                says(&state);
                last = state;
            }
            let rest = rest(!self.host.waiting().await.is_empty(), failures);
            sleep(SHORTEST_REST).await;
            tokio::select! {
                () = sleep(rest.saturating_sub(SHORTEST_REST)) => {}
                Ok(_) = address.updated() => {}
                Ok(()) = bridged.changed() => {}
            }
        }
    }

    async fn once(&mut self, now: u64) -> (State, BTreeSet<MachineId>) {
        let waiting = self.host.waiting().await;
        let mut all = self.bridges.machines();
        all.extend(&waiting);
        self.addresses.keep_only(&all);
        if all.is_empty() {
            return (State::default(), BTreeSet::new());
        }
        let round = self.post.round(&all, &self.endpoint.addr(), now).await;
        let mut reached = BTreeSet::new();
        for (machine, address) in round.arrived {
            if self.addresses.put(machine, address) && !waiting.contains(&machine) {
                reached.insert(machine);
            }
        }
        reached.extend(self.meet(waiting).await);
        let state = State {
            wrong_clocks: round.wrong_clocks,
            failed: round.failed,
        };
        (state, reached)
    }

    async fn meet(&self, waiting: BTreeSet<MachineId>) -> BTreeSet<MachineId> {
        let mut meetings = JoinSet::new();
        for machine in waiting {
            let Some(address) = self.addresses.of(machine) else {
                continue;
            };
            let (host, endpoint) = (Arc::clone(&self.host), self.endpoint.clone());
            let relays = self.relays.clone();
            meetings.spawn(async move {
                let met = host.go_meet(&endpoint, address, &relays).await;
                met.is_ok().then_some(machine)
            });
        }
        meetings.join_all().await.into_iter().flatten().collect()
    }
}

fn rest(one_waits: bool, failures: u32) -> Duration {
    let usual = if one_waits { WHILE_ONE_WAITS } else { AT_REST };
    if failures == 0 {
        return usual;
    }
    let longer = WHILE_ONE_WAITS.saturating_mul(1 << failures.min(10));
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
    fn it_asks_less_when_the_server_does_not_answer() {
        let seconds = |one_waits, failures| rest(one_waits, failures).as_secs();
        let waiting: Vec<u64> = (0..7).map(|it| seconds(true, it)).collect();
        assert_eq!(waiting, [3, 6, 12, 24, 48, 60, 60]);
        assert_eq!((seconds(false, 0), seconds(false, 1)), (60, 6));
        assert_eq!(seconds(false, u32::MAX), 300);
    }
}
