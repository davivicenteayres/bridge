use std::collections::BTreeSet;
use std::path::Path;

use aws_lc_rs::digest::{SHA256, digest};

use super::moving::now;
use super::stuck::MAY_STILL_GO;
use super::{CoreHands, Why};
use crate::crossing::arrival::Arrivals;
use crate::crossing::ledger::{Crossing, CrossingId, LedgerError, Phase};
use crate::order::encoded;
use crate::peers::MachineId;
use crate::starting_again::{drop_let_go, let_go};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct InTheWay {
    pub is_one_going: bool,
    pub left: Vec<Crossing>,
    pub is_one_unread: bool,
}

impl InTheWay {
    const fn is_nothing(&self) -> bool {
        !self.is_one_going && !self.is_one_unread && self.left.is_empty()
    }

    fn ids(&self) -> Vec<CrossingId> {
        self.left.iter().map(|it| it.id.clone()).collect()
    }

    pub fn seen(&self) -> String {
        let mut ids: Vec<_> = self.left.iter().map(|it| it.id.as_str()).collect();
        ids.sort_unstable();
        ids.extend(self.is_one_unread.then_some("unread"));
        encoded::text(digest(&SHA256, ids.join(" ").as_bytes()).as_ref())
    }
}

impl CoreHands {
    pub fn in_the_way(&self, listed: &BTreeSet<MachineId>) -> InTheWay {
        self.in_the_way_at(listed, now())
    }

    pub(crate) fn in_the_way_at(&self, listed: &BTreeSet<MachineId>, now: u64) -> InTheWay {
        self.all_in_the_way(listed, now).unwrap_or(InTheWay {
            is_one_unread: true,
            ..InTheWay::default()
        })
    }

    fn all_in_the_way(&self, listed: &BTreeSet<MachineId>, now: u64) -> Result<InTheWay, Why> {
        let ledger = self.0.mover()?.arrivals.ledger();
        let unread = |_: LedgerError| Why::CrossingsUnread;
        let mut way = InTheWay {
            is_one_unread: ledger.unreadable().map_err(unread)? > 0,
            ..InTheWay::default()
        };
        for known in ledger.all_readable().map_err(unread)? {
            let last = self.0.last_advance(&known).max(ledger.last_written(&known));
            let is_recent = now.saturating_sub(last) < MAY_STILL_GO;
            let may_be_told = listed.contains(&known.with);
            match known.phase {
                Phase::Paused => way.left.push(known),
                Phase::Sent if !is_recent => way.left.push(known),
                _ if !known.is_unfinished() => {}
                Phase::Dead | Phase::Arrived | Phase::Back if !may_be_told => {}
                _ if is_recent => way.is_one_going = true,
                _ if may_be_told && known.is_open() => way.left.push(known),
                _ => {}
            }
        }
        Ok(way)
    }

    pub fn may_start_over(
        &self,
        seen: Option<&str>,
        listed: &BTreeSet<MachineId>,
    ) -> Option<Vec<CrossingId>> {
        self.may_start_over_at(seen, listed, now())
    }

    pub(crate) fn may_start_over_at(
        &self,
        seen: Option<&str>,
        listed: &BTreeSet<MachineId>,
        now: u64,
    ) -> Option<Vec<CrossingId>> {
        let way = self.in_the_way_at(listed, now);
        let has_said_yes = !way.is_one_going && seen == Some(way.seen().as_str());
        (way.is_nothing() || has_said_yes).then(|| way.ids())
    }
}

pub(super) fn let_go_what_was_left(arrivals: &Arrivals, list: &Path) {
    let Some(ids) = let_go(list) else {
        return;
    };
    let mut is_done = true;
    for id in &ids {
        is_done &= arrivals.ledger().lets_go(id, now()).is_ok_and(|was_sent| {
            if was_sent {
                arrivals.drop_leaving(id);
            }
            true
        });
    }
    if !is_done || !drop_let_go(list) {
        eprintln!("bridge-host: não soltei ainda um agente que ia mudar; volto a tentar.");
    }
}
