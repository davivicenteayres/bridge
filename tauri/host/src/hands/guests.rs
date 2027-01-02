use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use bridge_core::sessions::Session;
use serde::{Deserialize, Serialize};

use super::stuck::MAY_STILL_GO;
use super::{Core, CoreHands, Why, moving};
use crate::crossing::ledger::{Crossing, Ledger, Phase};
use crate::kept;
use crate::link::ToBridge;
use crate::peers::MachineId;

const FILE: &str = "opened-by-others.json";
const MOST_KEPT: usize = 200;
const LOOKS_EVERY: Duration = Duration::from_mins(1);
const MISSES_TO_LET_GO: u8 = 2;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OpenedByAnother {
    agent: String,
    by: MachineId,
}

pub(super) fn remember(folder: &Path, short_id: &str, by: MachineId) -> bool {
    let mut all: Vec<OpenedByAnother> = kept::read(folder, FILE).unwrap_or_default();
    all.retain(|one| one.agent != short_id);
    all.push(OpenedByAnother {
        agent: short_id.to_owned(),
        by,
    });
    let from = all.len().saturating_sub(MOST_KEPT);
    serde_json::to_vec(&all[from..]).is_ok_and(|bytes| kept::write(folder, FILE, &bytes).is_ok())
}

fn opened_by_others(folder: &Path) -> BTreeSet<String> {
    let all: Vec<OpenedByAnother> = kept::read(folder, FILE).unwrap_or_default();
    all.into_iter().map(|one| one.agent).collect()
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Came {
    coming: BTreeSet<String>,
    here: BTreeSet<String>,
}

impl Came {
    fn of(mut all: Vec<Crossing>, goes_on: impl Fn(&Crossing) -> bool) -> Self {
        all.sort_by_key(|known| known.since);
        let (mut came, mut ours) = (Self::default(), BTreeSet::new());
        for known in all {
            let agent = known.agent.to_ascii_lowercase();
            match known.phase {
                Phase::Asked | Phase::Dead => {}
                Phase::Receiving | Phase::Waking if goes_on(&known) => {
                    came.coming.insert(agent);
                }
                Phase::Receiving => {}
                Phase::Waking => {
                    came.here.insert(agent);
                }
                Phase::Arrived if !ours.contains(&agent) => {
                    came.here.insert(agent);
                }
                Phase::Arrived => {}
                Phase::Paused | Phase::Sent | Phase::Released | Phase::Back | Phase::GaveWay => {
                    if !came.here.contains(&agent) {
                        ours.insert(agent);
                    }
                }
            }
        }
        came
    }
}

#[derive(Debug, Default)]
struct Count {
    told: Option<usize>,
    misses: u8,
}

impl Count {
    fn next(&mut self, seen: Option<usize>) -> Option<usize> {
        let seen = seen?;
        if self.told.is_some_and(|told| seen < told) {
            self.misses += 1;
            if self.misses < MISSES_TO_LET_GO {
                return None;
            }
        }
        self.misses = 0;
        let is_new = self.told != Some(seen);
        self.told = Some(seen);
        is_new.then_some(seen)
    }
}

fn is_one_of(session: &Session, came: &Came, opened: &BTreeSet<String>) -> bool {
    let agent = session.session_id.as_deref().map(str::to_ascii_lowercase);
    agent.is_some_and(|agent| {
        !came.coming.contains(&agent)
            && (came.here.contains(&agent)
                || agent.get(..8).is_some_and(|short| opened.contains(short)))
    }) || session
        .short_id
        .as_ref()
        .is_some_and(|short| opened.contains(short))
}

impl Core {
    fn goes_on(&self, ledger: &Ledger, known: &Crossing, now: u64) -> bool {
        let last = self.last_advance(known).max(ledger.last_written(known));
        now.saturating_sub(last) < MAY_STILL_GO
    }

    pub(super) async fn guests_at(&self, now: u64) -> Result<usize, Why> {
        let came = match self.mover() {
            Ok(mover) => {
                let ledger = mover.arrivals.ledger();
                let all = ledger.all_readable().map_err(moving::refused)?;
                Came::of(all, |known| self.goes_on(ledger, known, now))
            }
            Err(_) => Came::default(),
        };
        let opened = opened_by_others(self.shelf.folder());
        if came.here.is_empty() && opened.is_empty() {
            return Ok(came.coming.len());
        }
        let alive = self.sessions().await?;
        let here = alive.iter().filter(|session| session.is_alive());
        let here = here.filter(|session| is_one_of(session, &came, &opened));
        Ok(came.coming.len() + here.count())
    }
}

impl CoreHands {
    pub async fn keep_counting_guests(self, tells: impl Fn(ToBridge)) {
        let mut count = Count::default();
        loop {
            if let Some(now) = count.next(self.0.guests_at(moving::now()).await.ok()) {
                tells(ToBridge::Guests(now));
            }
            tokio::time::sleep(LOOKS_EVERY).await;
        }
    }
}

#[cfg(test)]
mod tests;
