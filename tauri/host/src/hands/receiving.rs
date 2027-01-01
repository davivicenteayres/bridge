use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use bridge_core::sessions::{self, SessionResume, Woken, live_names};
use serde::{Deserialize, Serialize};

use super::carrying::Digest;
use super::moving::{Arrival, Followed, Mover, now, refused, theirs};
use super::{AgentKind, Core, LONGEST_NAME, Why, held};
use crate::crossing::arrival::{ArrivalError, Arrivals, Landed};
use crate::crossing::bundle::{BundleError, Total};
use crate::crossing::home::{HomeError, TalkId};
use crate::crossing::ledger::{
    Crossing, CrossingId, Fate, Landing, LedgerError, LeftOut, Phase, WhyLeftOut,
};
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

#[derive(Clone, Copy)]
pub struct Comes {
    pub with: MachineId,
    pub is_brought: bool,
}

impl Comes {
    pub const fn of(known: &Crossing) -> Self {
        Self {
            with: known.with,
            is_brought: known.is_brought,
        }
    }
}

pub struct Opens {
    pub preset: bridge_core::Preset,
    pub left_out: LeftOut,
    pub is_trusted: bool,
}

impl Core {
    pub(super) async fn take(&self, from: MachineId, taking: Taking) -> Result<u64, Why> {
        let mover = self.mover()?;
        let mut taking = taking;
        taking.landing.through = self.through(from, &taking.agent, taking.landing.through)?;
        let known = mover.arrivals.ledger().get(&taking.crossing);
        if known.map_err(refused)?.is_none() {
            let comes = Comes {
                with: from,
                is_brought: false,
            };
            self.can_land(&taking.agent, &taking.landing, comes).await?;
            mover.has_room(taking.total)?;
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

    pub(super) async fn can_land(
        &self,
        agent: &str,
        landing: &Landing,
        comes: Comes,
    ) -> Result<LeftOut, Why> {
        if TalkId::new(agent).is_none() || !is_a_name(&landing.name) {
            return Err(Why::NotUnderstood);
        }
        if landing.kind == AgentKind::Unknown {
            return Err(Why::KindUnknown);
        }
        let left_out = self.preset_for(landing, comes)?.left_out;
        let folder = if landing.creates {
            self.shelf.new_project(landing.project.as_deref())?;
            self.shelf.folder_of(None)?
        } else {
            self.shelf.folder_of(landing.project.as_deref())?
        };
        self.nobody_awake(agent).await?;
        self.leaves_no_worktree(agent).await?;
        self.name_is_free(&landing.name).await?;
        if self.holds(agent, true)? {
            return Err(Why::Moving);
        }
        let arrivals = Arc::clone(&self.mover()?.arrivals);
        off_the_line(move || arrivals.can_take(Path::new(&folder)))
            .await?
            .map_err(|why| not_placed(&why))?;
        Ok(left_out)
    }

    async fn leaves_no_worktree(&self, agent: &str) -> Result<(), Why> {
        let listed = self.listed(agent).await?;
        if listed.is_some_and(|one| self.sessions.works_in_a_worktree(&one)) {
            return Err(Why::WorktreeThere);
        }
        Ok(())
    }

    pub(super) fn preset_for(&self, landing: &Landing, comes: Comes) -> Result<Opens, Why> {
        let mut preset = if comes.is_brought {
            self.shelf.any_preset(&landing.preset)?
        } else {
            self.shelf.preset(&landing.preset)?
        };
        let only_receives = (!self.controls(comes.with)).then_some(comes.with);
        let why = match landing.through.or(only_receives) {
            Some(through) => Some(WhyLeftOut::Through(through)),
            None => (!preset.open_from_others).then_some(WhyLeftOut::NotOpenFromOutside),
        };
        let is_trusted = why.is_none();
        if is_trusted || !(preset.skip_permissions || preset.read_outside) {
            return Ok(Opens {
                preset,
                left_out: LeftOut::default(),
                is_trusted,
            });
        }
        let left_out = LeftOut {
            why,
            skips_permissions: preset.skip_permissions,
            reads_outside: preset.read_outside,
        };
        preset.skip_permissions = false;
        preset.read_outside = false;
        Ok(Opens {
            preset,
            left_out,
            is_trusted,
        })
    }

    fn could_not_read(&self, id: &CrossingId) {
        let left_out = LeftOut {
            why: Some(WhyLeftOut::ClaudeCodeWontRead),
            skips_permissions: false,
            reads_outside: true,
        };
        if let Ok(mover) = self.mover() {
            let _is_kept = mover.arrivals.ledger().opens_without(id, left_out).is_ok();
        }
    }

    fn controls(&self, machine: MachineId) -> bool {
        held(&self.controllers).contains(&machine)
    }

    pub(super) fn through(
        &self,
        from: MachineId,
        agent: &str,
        told: Option<MachineId>,
    ) -> Result<Option<MachineId>, Why> {
        if !self.controls(from) {
            return Ok(Some(from));
        }
        let this_one = self.this_one.get().copied();
        let ledger = self.mover()?.arrivals.ledger();
        let before = ledger.through_other_than(agent, this_one);
        let told = told.filter(|it| Some(*it) != this_one);
        Ok(told.or(before.map_err(refused)?))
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
        let of = id.clone();
        let kept = off_the_line(move || arrivals.keep(&of, from, at, &piece)).await?;
        let kept = kept.map_err(|why| not_placed(&why))?;
        self.advances(id);
        Ok(kept)
    }

    pub(super) async fn unpacked(&self, from: MachineId, id: &CrossingId) -> Result<(), Why> {
        let (arrivals, which) = (Arc::clone(&self.mover()?.arrivals), id.clone());
        off_the_line(move || arrivals.prepare(&which, from))
            .await?
            .map_err(|why| not_placed(&why))
    }

    pub(super) async fn land(
        &self,
        from: MachineId,
        id: &CrossingId,
        accepted: Option<Digest>,
    ) -> Result<Followed, Why> {
        let mover = self.mover()?;
        let known = mover.arrivals.ledger().get(id).map_err(refused)?;
        let known = known
            .filter(|known| known.with == from)
            .ok_or(Why::CrossingClosed)?;
        match known.phase {
            Phase::Receiving => {}
            Phase::Arrived => return self.arrival_of(&known).await,
            _ => return Err(Why::CrossingClosed),
        }
        let landing = known.landing.clone().ok_or(Why::CrossingClosed)?;
        let opens = self.preset_for(&landing, Comes::of(&known))?;
        let noted = mover.arrivals.ledger().opens_without(id, opens.left_out);
        noted.map_err(refused)?;
        self.unpacked(from, id).await?;
        self.nobody_awake(&known.agent).await?;
        if !landing.creates {
            let project = self.shelf.folder_of(landing.project.as_deref())?;
            let (arrivals, which) = (Arc::clone(&mover.arrivals), id.clone());
            off_the_line(move || arrivals.fits(&which, from, Path::new(&project)))
                .await?
                .map_err(|why| not_placed(&why))?;
            self.nobody_awake(&known.agent).await?;
        }
        if let Some(ready) = self.code_in(&known).await? {
            self.place_code(&known, &ready, accepted).await?;
        }
        let placed = mover.arrivals.ledger().get(id).map_err(refused)?;
        let known = placed.ok_or(Why::CrossingClosed)?;
        let folder = self.folder_for(&known)?;
        let landed = self.open_what_came(&known, &landing, &opens, folder).await;
        match &landed {
            Ok(_) => self.code_stays(&known).await?,
            Err(_) => {
                let now = mover.arrivals.ledger().get(id).map_err(refused)?;
                if now.is_some_and(|now| matches!(now.phase, Phase::Receiving | Phase::Dead)) {
                    self.take_code_back(&known).await?;
                }
            }
        }
        landed
    }

    async fn open_what_came(
        &self,
        known: &Crossing,
        landing: &Landing,
        opens: &Opens,
        folder: String,
    ) -> Result<Followed, Why> {
        let mover = self.mover()?;
        let (id, from) = (&known.id, known.with);
        self.leaves_no_worktree(&known.agent).await?;
        if let Some(listed) = self.listed(&known.agent).await? {
            let short = listed.short_id.ok_or(Why::Failed)?;
            self.sessions
                .remove(&short)
                .await
                .map_err(|_| Why::Failed)?;
        }
        let (arrivals, which, project) = (Arc::clone(&mover.arrivals), id.clone(), folder.clone());
        let landed = off_the_line(move || arrivals.land(&which, from, Path::new(&project), now()));
        let Landed::Wake(talk, aside) = landed.await?.map_err(|why| not_placed(&why))? else {
            return Ok(Followed::Arrived(Arrival::Asleep));
        };
        if let Some(aside) = aside {
            let folder = aside.to_string_lossy().into_owned();
            let noted = mover.arrivals.ledger().kept_talk(id, Some(folder));
            noted.map_err(refused)?;
        }
        if let Ok(parted) = std::fs::metadata(&talk.file) {
            let noted = mover.arrivals.ledger().parted_at(id, parted.len());
            noted.map_err(refused)?;
        }
        let arrival = self.wake_here(known, landing, opens, folder).await;
        let closed = mover
            .arrivals
            .landed(id, from, arrival != Arrival::Awake, now());
        closed.map_err(|_| Why::CrossingsUnread)?;
        Ok(Followed::Arrived(arrival))
    }

    async fn arrival_of(&self, known: &Crossing) -> Result<Followed, Why> {
        let listed = if known.is_asleep {
            self.listed(&known.agent).await?
        } else {
            None
        };
        let is_awake = !known.is_asleep || listed.is_some_and(|one| one.is_alive());
        Ok(Followed::Arrived(if is_awake {
            Arrival::Awake
        } else {
            Arrival::Asleep
        }))
    }

    pub(super) async fn close_what_was_waking(&self) -> Result<(), Why> {
        let Ok(mover) = self.mover() else {
            return Ok(());
        };
        let all = mover.arrivals.ledger().all_readable().map_err(refused)?;
        for known in all.iter().filter(|known| known.phase == Phase::Waking) {
            let listed = self.listed(&known.agent).await?;
            let is_asleep = !listed.is_some_and(|one| one.is_alive());
            let closed = mover
                .arrivals
                .landed(&known.id, known.with, is_asleep, now());
            closed.map_err(|_| Why::CrossingsUnread)?;
            self.code_stays(known).await?;
        }
        Ok(())
    }

    pub(super) async fn wake_here(
        &self,
        known: &Crossing,
        landing: &Landing,
        opens: &Opens,
        folder: String,
    ) -> Arrival {
        let models = self.shelf.models();
        let request = SessionResume {
            session_id: known.agent.clone(),
            folder: Some(folder),
            message: None,
            options: sessions::options(&opens.preset, self.shelf.mcp_config(), &models),
            name: Some(landing.name.clone()),
        };

        let steps = if opens.is_trusted {
            self.shelf.accepted_steps()
        } else {
            HashSet::new()
        };
        match self.sessions.accepting(steps).wake(&request).await {
            Ok(Woken::Back(started)) if started.is_copy() => {
                match self.sessions.stop(&started.short_id).await {
                    Ok(()) => Arrival::Asleep,
                    Err(_) => Arrival::CopyAwake,
                }
            }
            Ok(Woken::Back(started)) => {
                if started.without_reading.is_some() {
                    self.could_not_read(&known.id);
                }
                self.shelf.remember(&started.short_id, &opens.preset.id);
                Arrival::Awake
            }
            Ok(Woken::AlreadyRunning(_)) => Arrival::Awake,
            Err(_) => Arrival::Asleep,
        }
    }

    pub(super) async fn fate(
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
            Ok(Fate::NeverArrives) => {
                if let Some(known) = mover.arrivals.ledger().get(id).map_err(refused)? {
                    self.take_code_back(&known).await?;
                }
                Ok(Followed::NeverArrives)
            }
            Ok(Fate::GaveWay) => Ok(Followed::GaveWay),
            Ok(Fate::Arrived) => {
                let known = mover.arrivals.ledger().get(id).map_err(refused)?;
                self.arrival_of(&known.ok_or(Why::CrossingsUnread)?).await
            }
            Err(why) => Err(not_placed(&why)),
        }
    }

    pub(super) async fn give_way(&self, from: MachineId, id: &CrossingId) -> Result<Followed, Why> {
        let ledger = self.mover()?.arrivals.ledger();
        let known = theirs(ledger.get(id), from)?;
        if known.phase != Phase::GaveWay {
            self.nobody_awake(&known.agent).await?;
            ledger.gave_way(id, from, now()).map_err(refused)?;
            self.leaves_the_list(&known).await;
        }
        Ok(Followed::GaveWay)
    }

    pub(super) async fn name_is_free(&self, name: &str) -> Result<(), Why> {
        let sessions = self.sessions().await?;
        let name = name.trim().to_lowercase();
        let mut live = live_names(&sessions).into_iter();
        if live.any(|live| live.to_lowercase() == name) {
            return Err(Why::NameTaken);
        }
        Ok(())
    }

    pub(super) async fn nobody_awake(&self, agent: &str) -> Result<(), Why> {
        let listed = self.listed(agent).await?;
        if listed.is_some_and(|one| one.is_alive()) {
            return Err(Why::StillRunning);
        }
        Ok(())
    }
}

impl Mover {
    pub(super) fn has_room(&self, total: Total) -> Result<(), Why> {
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
