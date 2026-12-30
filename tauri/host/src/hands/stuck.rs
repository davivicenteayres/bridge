use std::collections::BTreeSet;

use bridge_core::sessions::Session;
use serde::{Deserialize, Serialize};

use super::moving::now;
use super::{Core, CoreHands, Why, held};
use crate::crossing::ledger::{Crossing, CrossingId, Phase};
use crate::peers::MachineId;

pub(crate) const MAY_STILL_GO: u64 = 10 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum May {
    TurnOn,
    TurnOnAnyway,
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stuck {
    pub crossing: CrossingId,
    pub with: MachineId,
    pub agent: String,
    pub name: Option<String>,
    pub may: May,
}

impl CoreHands {
    pub async fn stuck(&self) -> Result<Vec<Stuck>, Why> {
        self.stuck_at(now()).await
    }

    pub(crate) async fn stuck_at(&self, now: u64) -> Result<Vec<Stuck>, Why> {
        let core = &self.0;
        let Ok(_alone) = core.conducting.try_lock() else {
            return Ok(Vec::new());
        };
        let (known, _) = self.crossings()?;
        let mut alive = None;
        let mut stuck = Vec::new();
        for one in known {
            let last = core.last_advance(&one);
            let Some(may) = may(one.phase, now.saturating_sub(last) >= MAY_STILL_GO) else {
                continue;
            };
            if may != May::Cancel {
                let ledger = core.mover()?.arrivals.ledger();
                let holding = ledger.holding(&one.agent);
                if !matches!(holding, Ok(Some(it)) if it.id == one.id) {
                    continue;
                }
                if alive.is_none() {
                    alive = Some(core.alive().await);
                }
                let Some(Some(alive)) = &alive else {
                    continue;
                };
                if alive.contains(&one.agent) {
                    if matches!(one.phase, Phase::Arrived | Phase::Back) {
                        core.has_woken(&one);
                    }
                    continue;
                }
            }
            let landed = one.landing.map(|landing| landing.name);
            stuck.push(Stuck {
                crossing: one.id,
                with: one.with,
                agent: one.agent,
                name: landed.or_else(|| one.stood.and_then(|stood| stood.name)),
                may,
            });
        }
        Ok(stuck)
    }
}

impl Core {
    async fn alive(&self) -> Option<BTreeSet<String>> {
        let list = self.sessions.list().await;
        let alive = list.sessions.into_iter().filter(Session::is_alive);
        let alive = alive.filter_map(|one| one.session_id).collect();
        list.problem.is_none().then_some(alive)
    }

    pub(super) fn advances(&self, id: &CrossingId) {
        held(&self.advanced).insert(id.as_str().to_owned(), now());
    }

    fn last_advance(&self, known: &Crossing) -> u64 {
        let advanced = held(&self.advanced).get(known.id.as_str()).copied();
        advanced.map_or(known.since, |at| at.max(known.since))
    }
}

const fn may(phase: Phase, has_waited: bool) -> Option<May> {
    match phase {
        Phase::Arrived | Phase::Back => Some(May::TurnOn),
        Phase::Paused if has_waited => Some(May::TurnOn),
        Phase::Sent if has_waited => Some(May::TurnOnAnyway),
        Phase::Asked | Phase::Receiving if has_waited => Some(May::Cancel),
        _ => None,
    }
}
