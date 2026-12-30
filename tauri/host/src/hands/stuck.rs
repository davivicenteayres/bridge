use serde::Serialize;

use super::moving::{now, refused};
use super::{CoreHands, Why};
use crate::crossing::ledger::{Crossing, CrossingId, Phase};
use crate::peers::MachineId;

pub(crate) const MAY_STILL_GO: u64 = 10 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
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
        let mut stuck = Vec::new();
        for one in known {
            let Some(may) = may(&one, now) else {
                continue;
            };
            if may != May::Cancel {
                let ledger = core.mover()?.arrivals.ledger();
                let held = ledger.holding(&one.agent).map_err(refused)?;
                let listed = core.listed(&one.agent).await?;
                if held.is_none_or(|held| held.id != one.id)
                    || listed.is_some_and(|it| it.is_alive())
                {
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

fn may(known: &Crossing, now: u64) -> Option<May> {
    let has_waited = now.saturating_sub(known.since) >= MAY_STILL_GO;
    match known.phase {
        Phase::Arrived | Phase::Back => Some(May::TurnOn),
        Phase::Paused if has_waited => Some(May::TurnOn),
        Phase::Sent if has_waited => Some(May::TurnOnAnyway),
        Phase::Asked | Phase::Receiving if has_waited => Some(May::Cancel),
        _ => None,
    }
}
