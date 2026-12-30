use std::path::Path;
use std::sync::Arc;

use bridge_core::sessions::{self, SessionResume, Woken};
use serde::{Deserialize, Serialize};

use super::moving::{Followed, Mover, now, refused};
use super::{Core, LONGEST_NAME, Why};
use crate::crossing::arrival::{ArrivalError, Arrivals, Landed};
use crate::crossing::bundle::{BundleError, Total};
use crate::crossing::home::{HomeError, TalkId};
use crate::crossing::ledger::{Crossing, CrossingId, Fate, Landing, LedgerError, Phase};
use crate::crossing::parcel::PieceError;
use crate::peers::MachineId;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Taking {
    pub crossing: CrossingId,
    pub agent: String,
    pub total: Total,
    pub landing: Landing,
}

impl Core {
    pub(super) async fn take(&self, from: MachineId, taking: Taking) -> Result<u64, Why> {
        let mover = self.mover()?;
        let landing = &taking.landing;
        if TalkId::new(&taking.agent).is_none() || !is_a_name(&landing.name) {
            return Err(Why::NotUnderstood);
        }
        self.shelf.preset(&landing.preset)?;
        let folder = self.shelf.folder_of(landing.project.as_deref())?;
        let known = mover.arrivals.ledger().get(&taking.crossing);
        if known.map_err(refused)?.is_none() {
            self.nobody_awake(&taking.agent).await?;
            if self.holds(&taking.agent, true)? {
                return Err(Why::Moving);
            }
            mover.has_room(taking.total)?;
            let arrivals = Arc::clone(&mover.arrivals);
            let checked = move || arrivals.can_take(Path::new(&folder));
            off_the_line(checked)
                .await?
                .map_err(|why| not_placed(&why))?;
        }
        let receiving = mover.arrivals.ledger().receive(
            &taking.crossing,
            from,
            &taking.agent,
            taking.total,
            Some(taking.landing),
            now(),
        );
        receiving
            .map_err(refused)?
            .have()
            .map_err(|_| Why::CrossingsUnread)
    }

    pub(super) fn expects(&self, from: MachineId) -> bool {
        self.mover().is_ok_and(|mover| {
            let all = mover.arrivals.ledger().all().unwrap_or_default();
            all.iter()
                .any(|known| known.with == from && known.phase == Phase::Receiving)
        })
    }

    pub(super) async fn keep(
        &self,
        from: MachineId,
        id: &CrossingId,
        at: u64,
        piece: Vec<u8>,
    ) -> Result<u64, Why> {
        let arrivals = Arc::clone(&self.mover()?.arrivals);
        let id = id.clone();
        let kept = off_the_line(move || arrivals.keep(&id, from, at, &piece)).await?;
        kept.map_err(|why| not_placed(&why))
    }

    pub(super) async fn land(&self, from: MachineId, id: &CrossingId) -> Result<Followed, Why> {
        let mover = self.mover()?;
        let known = mover.arrivals.ledger().get(id).map_err(refused)?;
        let known = known
            .filter(|known| known.with == from)
            .ok_or(Why::CrossingClosed)?;
        match known.phase {
            Phase::Receiving => {}
            Phase::Waking => return Ok(Followed::Arrived { is_asleep: true }),
            Phase::Arrived => {
                return Ok(Followed::Arrived {
                    is_asleep: known.is_asleep,
                });
            }
            _ => return Err(Why::CrossingClosed),
        }
        let landing = known.landing.clone().ok_or(Why::CrossingClosed)?;
        let preset = self.shelf.preset(&landing.preset)?;
        let folder = self.shelf.folder_of(landing.project.as_deref())?;
        let (arrivals, which) = (Arc::clone(&mover.arrivals), id.clone());
        off_the_line(move || arrivals.prepare(&which, from))
            .await?
            .map_err(|why| not_placed(&why))?;
        self.nobody_awake(&known.agent).await?;
        if let Some(listed) = self.listed(&known.agent).await? {
            let short = listed.short_id.ok_or(Why::Failed)?;
            self.sessions
                .remove(&short)
                .await
                .map_err(|_| Why::Failed)?;
        }
        let (arrivals, which, project) = (Arc::clone(&mover.arrivals), id.clone(), folder.clone());
        let landed = off_the_line(move || arrivals.land(&which, from, Path::new(&project), now()));
        if landed.await?.map_err(|why| not_placed(&why))? == Landed::StaysAsleep {
            return Ok(Followed::Arrived { is_asleep: true });
        }
        let is_awake = self.wake_here(&known, &landing, &preset, folder).await;
        let closed = mover.arrivals.landed(id, from, !is_awake, now());
        closed.map_err(|_| Why::CrossingsUnread)?;
        Ok(Followed::Arrived {
            is_asleep: !is_awake,
        })
    }

    async fn wake_here(
        &self,
        known: &Crossing,
        landing: &Landing,
        preset: &bridge_core::Preset,
        folder: String,
    ) -> bool {
        let models = self.shelf.models();
        let request = SessionResume {
            session_id: known.agent.clone(),
            folder: Some(folder),
            message: None,
            options: sessions::options(preset, self.shelf.mcp_config(), &models),
            name: Some(landing.name.clone()),
        };
        let accepting = self.sessions.accepting(self.shelf.accepted_steps());
        match accepting.wake(&request).await {
            Ok(Woken::Back(started)) if started.is_copy() => {
                let _is_stopped = self.sessions.stop(&started.short_id).await.is_ok();
                false
            }
            Ok(Woken::Back(started)) => {
                self.shelf.remember(&started.short_id, &preset.id);
                true
            }
            Ok(Woken::AlreadyRunning(_)) => true,
            Err(_) => false,
        }
    }

    pub(super) fn fate(
        &self,
        from: MachineId,
        id: &CrossingId,
        agent: &str,
    ) -> Result<Followed, Why> {
        let mover = self.mover()?;
        if TalkId::new(agent).is_none() {
            return Err(Why::NotUnderstood);
        }
        match mover.arrivals.fate(id, from, agent, now()) {
            Ok(Fate::NeverArrives) => Ok(Followed::NeverArrives),
            Ok(Fate::Arrived) => {
                let known = mover.arrivals.ledger().get(id).map_err(refused)?;
                Ok(Followed::Arrived {
                    is_asleep: known.is_none_or(|known| known.is_asleep),
                })
            }
            Err(why) => Err(not_placed(&why)),
        }
    }

    async fn nobody_awake(&self, agent: &str) -> Result<(), Why> {
        let listed = self.listed(agent).await?;
        if listed.is_some_and(|one| one.is_alive()) {
            return Err(Why::StillRunning);
        }
        Ok(())
    }
}

impl Mover {
    fn has_room(&self, total: Total) -> Result<(), Why> {
        let needs = total.bytes.saturating_mul(2);
        match (self.look.free_bytes)(self.arrivals.ledger().folder()) {
            Some(free) if free < needs => Err(Why::NoRoom),
            _ => Ok(()),
        }
    }
}

fn is_a_name(name: &str) -> bool {
    !name.trim().is_empty()
        && !name.starts_with('-')
        && name.chars().count() <= LONGEST_NAME
        && !name.chars().any(char::is_control)
}

async fn off_the_line<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Why> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| Why::Failed)
}

fn not_placed(why: &ArrivalError) -> Why {
    match why {
        ArrivalError::Ledger(LedgerError::Full) => Why::TooManyOrders,
        ArrivalError::Ledger(LedgerError::Disk) => Why::CrossingsUnread,
        ArrivalError::Ledger(_) | ArrivalError::NotReady => Why::CrossingClosed,
        ArrivalError::Home(HomeError::Twice) => Why::TalkTwice,
        ArrivalError::Home(HomeError::NotTheSameTalk) => Why::TalkNotTheSame,
        ArrivalError::Home(HomeError::FolderName) => Why::FolderName,
        ArrivalError::Home(HomeError::Changed | HomeError::Disk(_)) => Why::TalkUnread,
        ArrivalError::Bundle(BundleError::Disk(_)) | ArrivalError::Piece(PieceError::Disk) => {
            Why::CrossingsUnread
        }
        ArrivalError::Bundle(_) => Why::TalkUnpackable,
        ArrivalError::Piece(PieceError::TooMuch) => Why::TalkTooBig,
        ArrivalError::Piece(_) => Why::TalkChanged,
    }
}

impl Arrivals {
    fn can_take(&self, project: &Path) -> Result<(), ArrivalError> {
        Ok(self.home().can_take(project, self.ledger().folder())?)
    }
}
