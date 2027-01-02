use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bridge_core::sessions::{Kind, Session, SessionResume, Status, Woken};
use bridge_core::{CommandRequest, CommandRunner};
use serde::{Deserialize, Serialize};

use super::carrying::{Digest, Wanted};
use super::receiving::{Comes, Taking};
use super::starting::let_go_what_was_left;
use super::{AgentKind, Core, Outcome, Still, Why, go, held};
use crate::crossing::arrival::{ArrivalError, Arrivals};
use crate::crossing::bundle::{BundleError, Total, pack, weigh};
use crate::crossing::home::{Home, Talk, TalkId};
use crate::crossing::ledger::Stands;
use crate::crossing::ledger::{
    Code, Crossing, CrossingId, Holds, Landing, LedgerError, LeftOut, Phase, Process, Proof, Stood,
    Stopped,
};
use crate::crossing::parcel::{Incoming, PIECE, PieceError, piece_at};
use crate::disk::free_bytes;
use crate::peers::MachineId;
use crate::process::{is_gone, started};

const LOOK_EVERY: Duration = Duration::from_millis(200);
const LOOKS: usize = 150;
const GIT_PATIENCE: Duration = Duration::from_secs(20);

const OPEN_AGAIN: Duration = Duration::from_secs(1);
const LOOK_AGAIN: Duration = Duration::from_secs(15);

type FreeBytes = Box<dyn Fn(&Path) -> Option<u64> + Send + Sync>;

pub struct Look {
    pub is_gone: Box<dyn Fn(i64) -> bool + Send + Sync>,
    pub started: Box<dyn Fn(i64) -> Option<String> + Send + Sync>,
    pub free_bytes: FreeBytes,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Moving {
    Give(Giving),
    Take(Taking),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Giving {
    pub kind: AgentKind,
    pub crossing: CrossingId,
    pub agent: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<Wanted>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Following {
    Release {
        crossing: CrossingId,
        total: Total,
    },
    Back {
        crossing: CrossingId,
    },
    Fits {
        agent: String,
        landing: Landing,
    },
    Have {
        crossing: CrossingId,
    },
    Land {
        crossing: CrossingId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        accepted: Option<Digest>,
    },
    Fate {
        crossing: CrossingId,
        agent: String,
    },
    GiveWay {
        crossing: CrossingId,
    },
    Two {
        crossing: CrossingId,
        here: Stands,
    },
    Choose {
        crossing: CrossingId,
        stays_there: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Leaving {
    pub total: Total,
    pub code: Code,
    #[serde(default)]
    pub through: Option<MachineId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Arrival {
    Awake,
    Asleep,
    CopyAwake,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Followed {
    Released { still_listed: bool },
    Back,
    BackAsleep,
    CopyAwake,
    Fits(LeftOut),
    Have(u64),
    Arrived(Arrival),
    NeverArrives,
    ThePersonTurnedItOn,
    GaveWay,
    Agreed,
    Stands(Stands),
}

pub struct Mover {
    pub arrivals: Arc<Arrivals>,
    pub look: Look,
    pub runner: Arc<dyn CommandRunner>,
}

pub enum Moves {
    Off,
    Unread,
    On(Opening),
}

type Opens = Box<dyn Fn() -> Result<Mover, ArrivalError> + Send + Sync>;

pub struct Opening {
    mover: OnceLock<Mover>,
    opens: Opens,
}

impl Core {
    pub(super) async fn move_agent(
        self: &Arc<Self>,
        from: MachineId,
        data: &str,
        still: Still<'_>,
    ) -> Result<Outcome, Why> {
        AgentKind::known_in(data)?;
        let moving = serde_json::from_str(data).map_err(|_| Why::NotUnderstood)?;
        let _turn = self.changing.lock().await;
        go(still)?;
        self.close_what_was_waking().await?;
        let giving = match moving {
            Moving::Give(giving) => giving,
            Moving::Take(taking) => {
                let have = self.take(from, taking).await?;
                return Ok(Outcome::Followed(Followed::Have(have)));
            }
        };
        let given = self.give(from, &giving, still).await;
        if given.as_ref().is_err_and(waits) {
            self.wait_for_the_rest();
        }
        given.map(Outcome::Leaving)
    }

    pub(super) async fn follow(
        self: &Arc<Self>,
        from: MachineId,
        data: &str,
        still: Still<'_>,
    ) -> Result<Outcome, Why> {
        AgentKind::known_in(data)?;
        let following = serde_json::from_str(data).map_err(|_| Why::NotUnderstood)?;
        let _turn = self.changing.lock().await;
        go(still)?;
        self.close_what_was_waking().await?;
        let followed = match following {
            Following::Release { crossing, total } => self.release(from, &crossing, total).await,
            Following::Back { crossing } => self.back(from, &crossing).await,
            Following::GiveWay { crossing } => self.give_way(from, &crossing).await,
            Following::Two { crossing, here } => self.hears_of_two(from, &crossing, here).await,
            Following::Choose {
                crossing,
                stays_there,
            } => self.hears_a_choice(from, &crossing, stays_there).await,
            Following::Fits { agent, landing } => {
                let mut landing = landing;
                landing.through = self.through(from, &agent, landing.through)?;
                let comes = Comes {
                    with: from,
                    is_brought: false,
                };
                let fits = self.can_land(&agent, &landing, comes).await;
                fits.map(Followed::Fits)
            }
            Following::Have { crossing } => self.have(from, &crossing),
            Following::Land { crossing, accepted } => self.land(from, &crossing, accepted).await,
            Following::Fate { crossing, agent } => self.fate(from, &crossing, &agent).await,
        };
        if followed.as_ref().is_err_and(waits) {
            self.wait_for_the_rest();
        }
        followed.map(Outcome::Followed)
    }

    pub(super) async fn turn_on_what_never_left(self: &Arc<Self>) {
        let Moves::On(opening) = &self.moves else {
            return self.finish_what_was_left().await;
        };
        if let Some(mover) = opening.mover.get() {
            stop_what_was_asked(mover);
            return self.finish_what_was_left().await;
        }
        let core = Arc::clone(self);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(OPEN_AGAIN).await;
                let again = Arc::clone(&core);
                let opened = tokio::task::spawn_blocking(move || again.open_again());
                if opened.await.is_ok_and(|is_open| is_open) {
                    return core.finish_what_was_left().await;
                }
            }
        });
    }

    fn open_again(&self) -> bool {
        let Moves::On(opening) = &self.moves else {
            return false;
        };
        let Ok(mover) = (opening.opens)() else {
            return false;
        };
        stop_what_was_asked(&mover);
        let is_open = opening.mover.set(mover).is_ok();
        if is_open {
            eprintln!("bridge-host: a pasta das mudanças já abriu.");
        }
        is_open
    }

    async fn finish_what_was_left(self: &Arc<Self>) {
        self.finish_code().await;
        if self.is_still_leaving().await {
            self.wait_for_the_rest();
        }
    }

    fn wait_for_the_rest(self: &Arc<Self>) {
        if self.waits_for_the_rest.swap(true, Ordering::AcqRel) {
            return;
        }
        let core = Arc::clone(self);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(LOOK_AGAIN).await;
                if !core.is_still_leaving().await {
                    return;
                }
            }
        });
    }

    async fn is_still_leaving(&self) -> bool {
        let _turn = self.changing.lock().await;
        let all = self
            .mover()
            .map(|mover| mover.arrivals.ledger().all_readable());
        let mut is_waiting = false;
        for known in all.into_iter().flatten().flatten() {
            if known.phase == Phase::Paused {
                is_waiting |= self.never_left(&known).await.is_err_and(|why| waits(&why));
            }
        }
        if !is_waiting {
            self.waits_for_the_rest.store(false, Ordering::Release);
        }
        is_waiting
    }

    pub(super) async fn piece(
        &self,
        from: MachineId,
        id: &CrossingId,
        at: u64,
    ) -> Result<Vec<u8>, Why> {
        let mover = self.mover()?;
        let known = theirs(mover.arrivals.ledger().get(id), from)?;
        let total = known.total.filter(|_| known.phase == Phase::Sent);
        let total = total.ok_or(Why::CrossingClosed)?;
        if at >= total.bytes {
            return Err(Why::CrossingClosed);
        }
        if at + PIECE as u64 >= total.bytes {
            self.is_as_it_left(mover, &known).await?;
        }
        let file = mover.arrivals.leaving_of(id);
        let read = tokio::task::spawn_blocking(move || piece_at(&file, at)).await;
        match read {
            Ok(Ok(piece)) => {
                self.advances(id);
                Ok(piece)
            }
            _ => Err(Why::TalkUnread),
        }
    }

    async fn is_as_it_left(&self, mover: &Mover, known: &Crossing) -> Result<(), Why> {
        let talk = TalkId::new(&known.agent).ok_or(Why::TalkUnread)?;
        let talk = mover.arrivals.home().find(&talk);
        let talk = talk.map_err(|_| Why::TalkUnread)?.ok_or(Why::TalkUnread)?;
        let listed = self.listed(&known.agent).await?;
        if listed.is_some_and(|one| one.is_alive()) {
            return Err(Why::StillRunning);
        }
        let code = mover.code_leaving(&known.id);
        if Some(weighed(&talk, code).await?) == known.total {
            Ok(())
        } else {
            Err(Why::TalkChanged)
        }
    }

    pub(super) fn holds(&self, agent: &str, is_alive: bool) -> Result<bool, Why> {
        Ok(self.all_holds()?.of(agent).keeps(is_alive))
    }

    pub(super) fn on_the_way(&self) -> Vec<Crossing> {
        let Ok(mover) = self.mover() else {
            return Vec::new();
        };
        let all = mover.arrivals.ledger().all_readable().unwrap_or_default();
        let leaving = |one: &Crossing| matches!(one.phase, Phase::Paused | Phase::Sent);
        all.into_iter().filter(leaving).collect()
    }

    pub(super) fn all_holds(&self) -> Result<Holds, Why> {
        match &self.moves {
            Moves::Off => Ok(Holds::default()),
            Moves::Unread | Moves::On(_) => {
                let ledger = self.mover()?.arrivals.ledger();
                ledger.holds().map_err(refused)
            }
        }
    }

    pub(super) fn sweep(&self) -> bool {
        self.is_done(|arrivals| arrivals.sweep(now()).is_ok())
    }

    pub(super) fn forget_crossings(&self, from: MachineId, for_good: bool) -> bool {
        self.is_done(|arrivals| {
            if for_good {
                arrivals.forget(from, now()).is_ok()
            } else {
                arrivals.stop_receiving(from, now()).is_ok()
            }
        })
    }

    fn is_done(&self, act: impl FnOnce(&Arrivals) -> bool) -> bool {
        matches!(self.moves, Moves::Off) || self.mover().is_ok_and(|mover| act(&mover.arrivals))
    }

    fn have(&self, from: MachineId, id: &CrossingId) -> Result<Followed, Why> {
        let ledger = self.mover()?.arrivals.ledger();
        let known = theirs(ledger.get(id), from)?;
        let total = known.total.filter(|_| known.phase == Phase::Receiving);
        let total = total.ok_or(Why::CrossingClosed)?;
        let incoming = Incoming::at(&ledger.parts_of(id), total);
        let have = incoming.and_then(|incoming| incoming.have());
        have.map(Followed::Have).map_err(|_| Why::CrossingsUnread)
    }

    pub(super) fn mover(&self) -> Result<&Mover, Why> {
        match &self.moves {
            Moves::On(opening) => opening.mover.get().ok_or(Why::CrossingsUnread),
            Moves::Off | Moves::Unread => Err(Why::CrossingsUnread),
        }
    }

    async fn give(
        &self,
        from: MachineId,
        giving: &Giving,
        still: Still<'_>,
    ) -> Result<Leaving, Why> {
        let mover = self.mover()?;
        let ledger = mover.arrivals.ledger();
        let id = &giving.crossing;
        if let Some(known) = ledger.get(id).map_err(refused)? {
            let through = ledger
                .through_other_than(&giving.agent, Some(from))
                .map_err(refused)?;
            return again(&known, from, &giving.agent, through);
        }
        let through = ledger
            .through_other_than(&giving.agent, Some(from))
            .map_err(refused)?;
        let session = self.running(&giving.agent).await?;
        match session.status {
            Some(Status::Idle) => {}
            Some(Status::Waiting) => return Err(Why::NeedsAnswer),
            _ => return Err(Why::Busy),
        }
        if held(&self.waiting).count(&giving.agent) > 0 {
            return Err(Why::MessagesWaiting);
        }
        let code = match &giving.code {
            Some(wanted) => {
                self.may_leave(&session.cwd, wanted).await?;
                Code::Goes
            }
            None => mover.code_of(&session.cwd).await?,
        };
        let talk = TalkId::new(&giving.agent).ok_or(Why::NotFound)?;
        let talk = mover.arrivals.home().find(&talk);
        let talk = talk.map_err(|_| Why::TalkUnread)?.ok_or(Why::TalkUnread)?;
        weighed(&talk, None).await?;
        let process = session.pid.map(|pid| Process {
            pid,
            started: (mover.look.started)(pid),
        });
        let options = self
            .sessions
            .kept_options(&session, &self.shelf.instructions());
        let stopped = Stopped {
            process,
            code,
            stood: Some(Stood {
                folder: session.cwd.clone(),
                name: session.name.clone(),
                options: options.clone(),
            }),
        };
        go(still)?;
        ledger
            .paused(id, from, &giving.agent, stopped, now())
            .map_err(refused)?;
        let packed = self
            .stop_and_pack(mover, giving, &session, &talk, options.is_some())
            .await;
        let left = packed.and_then(|total| {
            go(still)?;
            ledger.weighed(id, from, total).map_err(refused)?;
            if let Ok(parted) = std::fs::metadata(&talk.file) {
                ledger.parted_at(id, parted.len()).map_err(refused)?;
            }
            ledger.sent(id, from, now()).map_err(refused)?;
            Ok(Leaving {
                total,
                code,
                through,
            })
        });
        if let Err(why) = left {
            let known = ledger.get(id).map_err(refused)?;
            let known = known.ok_or(Why::CrossingsUnread)?;
            if known.phase == Phase::Paused {
                self.never_left(&known).await?;
            }
            return Err(why);
        }
        left
    }

    async fn stop_and_pack(
        &self,
        mover: &Mover,
        giving: &Giving,
        session: &Session,
        talk: &Talk,
        comes_back_whole: bool,
    ) -> Result<Total, Why> {
        let short = session.short_id.as_deref().ok_or(Why::NotFound)?;
        let pid = session.pid.ok_or(Why::NotRunning)?;
        self.sessions.stop(short).await.map_err(|_| Why::Failed)?;
        if comes_back_whole {
            self.take_off(short).await;
        }
        let mut looks = 0;
        while !(mover.look.is_gone)(pid) {
            looks += 1;
            if looks > LOOKS {
                return Err(Why::DidNotLeave);
            }
            tokio::time::sleep(LOOK_EVERY).await;
        }
        self.stays_stopped(&giving.agent, comes_back_whole).await?;
        let id = &giving.crossing;
        if let Some(wanted) = &giving.code {
            self.pack_code(id, &giving.agent, &session.cwd, wanted)
                .await?;
        }
        let code = mover.code_leaving(id);
        let (talk, out) = (talk.clone(), mover.arrivals.leaving_of(id));
        blocking(move || pack(&talk.file, &talk.beside, code.as_deref(), &out)).await
    }

    async fn take_off(&self, short: &str) {
        // Whoever stays on the list is looked at again before each step there is no way back from.
        drop(self.sessions.remove(short).await);
    }

    async fn stays_stopped(&self, agent: &str, comes_back_whole: bool) -> Result<(), Why> {
        let Some(woken) = self.listed(agent).await?.filter(Session::is_alive) else {
            return Ok(());
        };
        let short = woken.short_id.as_deref().ok_or(Why::NotFound)?;
        self.sessions.stop(short).await.map_err(|_| Why::Failed)?;
        if comes_back_whole {
            self.take_off(short).await;
        }
        let again = self.listed(agent).await?;
        if again.is_some_and(|one| one.is_alive()) {
            return Err(Why::DidNotLeave);
        }
        Ok(())
    }

    async fn release(
        &self,
        from: MachineId,
        id: &CrossingId,
        total: Total,
    ) -> Result<Followed, Why> {
        let mover = self.mover()?;
        let ledger = mover.arrivals.ledger();
        let known = theirs(ledger.get(id), from)?;
        if known.back_by == Some(Proof::ThePerson) {
            return self.release_what_came_back(&known, total).await;
        }
        if known.phase != Phase::Released {
            if known.phase != Phase::Sent || known.total != Some(total) {
                return Err(Why::CrossingClosed);
            }
            self.is_as_it_left(mover, &known).await?;
        }
        ledger.release(id, from, total, now()).map_err(refused)?;
        mover.arrivals.drop_leaving(id);
        let listed = self.listed(&known.agent).await.ok().flatten();
        let still_listed = match listed {
            Some(session) => match session.short_id {
                Some(short) => self.sessions.remove(&short).await.is_err(),
                None => true,
            },
            None => false,
        };
        Ok(Followed::Released { still_listed })
    }

    async fn release_what_came_back(
        &self,
        known: &Crossing,
        total: Total,
    ) -> Result<Followed, Why> {
        let listed = self.listed(&known.agent).await?;
        let is_alive = listed.as_ref().is_some_and(Session::is_alive);
        if known.phase == Phase::Back && is_alive {
            return Ok(Followed::ThePersonTurnedItOn);
        }
        let ledger = self.mover()?.arrivals.ledger();
        let released = ledger.stopped_after_coming_back(&known.id, known.with, total, now());
        released.map_err(refused)?;
        Ok(Followed::Released {
            still_listed: !self.leaves_the_list(known).await,
        })
    }

    async fn back(&self, from: MachineId, id: &CrossingId) -> Result<Followed, Why> {
        let mover = self.mover()?;
        let ledger = mover.arrivals.ledger();
        let known = ledger.get(id).map_err(refused)?;
        if known.is_none() {
            mover
                .arrivals
                .fate(id, from, "", now())
                .map_err(|_| Why::CrossingsUnread)?;
        }
        let known = theirs(Ok(known), from)?;
        if known.phase == Phase::Paused {
            return self.back_from_pause(&known).await;
        }
        ledger
            .back(id, from, Some(Proof::NeverArrives), now())
            .map_err(refused)?;
        mover.arrivals.drop_leaving(id);
        Ok(self.turn_on(&known).await)
    }

    pub(super) async fn back_from_pause(&self, known: &Crossing) -> Result<Followed, Why> {
        match self.never_left(known).await {
            Ok(()) => Ok(Followed::Back),
            Err(Why::StoppedNotBack) => Ok(Followed::BackAsleep),
            Err(Why::CopyAwake) => Ok(Followed::CopyAwake),
            Err(why) => Err(why),
        }
    }

    async fn never_left(&self, known: &Crossing) -> Result<(), Why> {
        let mover = self.mover()?;
        let ledger = mover.arrivals.ledger();
        let listed = self.listed(&known.agent).await?;
        if listed.is_some_and(|one| one.is_alive()) {
            mover.arrivals.drop_leaving(&known.id);
            self.has_woken(known);
            let closed = ledger.back(&known.id, known.with, None, now());
            return closed.map_err(refused);
        }
        if known
            .process
            .as_ref()
            .is_some_and(|one| mover.look.runs(one))
        {
            return Err(Why::DidNotLeave);
        }
        mover.arrivals.drop_leaving(&known.id);
        let turned = self.turn_on(known).await;
        ledger
            .back(&known.id, known.with, None, now())
            .map_err(refused)?;
        match turned {
            Followed::BackAsleep => Err(Why::StoppedNotBack),
            Followed::CopyAwake => Err(Why::CopyAwake),
            _ => Ok(()),
        }
    }

    pub(super) async fn turn_on(&self, known: &Crossing) -> Followed {
        let turned = self.turned_on(known).await;
        if turned == Followed::Back {
            self.has_woken(known);
        }
        turned
    }

    pub(super) fn has_woken(&self, known: &Crossing) {
        let noted = self
            .mover()
            .map(|mover| mover.arrivals.ledger().woke(&known.id, known.with));
        if !matches!(noted, Ok(Ok(()))) {
            eprintln!("bridge-host: não ficou escrito que o agente ligou.");
        }
    }

    async fn turned_on(&self, known: &Crossing) -> Followed {
        let landed = known.landing.as_ref().and_then(|landing| {
            let opens = self.preset_for(landing, Comes::of(known)).ok()?;
            let folder = self.folder_for(known).ok()?;
            Some((landing, opens, folder))
        });
        if landed.is_none() && known.has_code {
            return Followed::BackAsleep;
        }
        if let Some((landing, opens, folder)) = landed {
            return match self.wake_here(known, landing, &opens, folder).await {
                Arrival::Awake => Followed::Back,
                Arrival::Asleep => Followed::BackAsleep,
                Arrival::CopyAwake => Followed::CopyAwake,
            };
        }
        let stood = known.stood.clone();
        let request = SessionResume {
            session_id: known.agent.clone(),
            folder: stood.as_ref().map(|stood| stood.folder.clone()),
            message: None,
            options: stood
                .as_ref()
                .and_then(|stood| stood.options.clone())
                .unwrap_or_default(),
            name: stood.and_then(|stood| stood.name),
        };
        match self.sessions.wake(&request).await {
            Ok(Woken::Back(started)) if started.is_copy() => {
                match self.sessions.stop(&started.short_id).await {
                    Ok(()) => Followed::BackAsleep,
                    Err(_) => Followed::CopyAwake,
                }
            }
            Ok(Woken::Back(_)) => Followed::Back,
            Ok(Woken::AlreadyRunning(_)) => Followed::Back,
            _ => Followed::BackAsleep,
        }
    }

    pub(super) async fn listed(&self, agent: &str) -> Result<Option<Session>, Why> {
        let mut sessions = self.sessions().await?.into_iter();
        Ok(sessions.find(|session| session.session_id.as_deref() == Some(agent)))
    }
}

pub(super) fn off_the_list(gone: Crossing) -> Option<Session> {
    let stood = gone.stood?;
    Some(Session {
        short_id: None,
        session_id: Some(gone.agent),
        name: stood.name,
        cwd: stood.folder,
        kind: Kind::Background,
        state: None,
        pid: None,
        status: None,
        waiting_for: None,
        started_at_ms: Some(0.0),
    })
}

impl Look {
    fn runs(&self, process: &Process) -> bool {
        if (self.is_gone)(process.pid) {
            return false;
        }
        let started = (self.started)(process.pid);
        process.started.is_none() || started.is_none() || started == process.started
    }
}

impl Moves {
    pub fn here(
        crossings: &Path,
        list: &Path,
        home: Option<&str>,
        runner: Arc<dyn CommandRunner>,
    ) -> Self {
        let Some(projects) = projects_of(home) else {
            return Self::Unread;
        };
        let (crossings, list) = (crossings.to_owned(), list.to_owned());
        Self::opening(Box::new(move || {
            let arrivals = Arrivals::open(&crossings, Home::at(projects.clone()), now())?;
            let_go_what_was_left(&arrivals, &list);
            Ok(Mover {
                arrivals: Arc::new(arrivals),
                look: Look {
                    is_gone: Box::new(is_gone),
                    started: Box::new(started),
                    free_bytes: Box::new(free_bytes),
                },
                runner: runner.clone(),
            })
        }))
    }

    #[cfg(test)]
    pub(super) fn ready(mover: Mover) -> Self {
        Self::On(Opening {
            mover: OnceLock::from(mover),
            opens: Box::new(|| Err(ArrivalError::NotReady)),
        })
    }

    pub(super) fn opening(opens: Opens) -> Self {
        let mover = OnceLock::new();
        match opens() {
            Ok(opened) => drop(mover.set(opened)),
            Err(why) => {
                eprintln!("bridge-host: a pasta das mudanças não abriu, e tento de novo: {why:?}");
            }
        }
        Self::On(Opening { mover, opens })
    }
}

impl Mover {
    async fn code_of(&self, folder: &str) -> Result<Code, Why> {
        let Some(changes) = self.git(folder, &["status", "--porcelain"]).await else {
            return Ok(Code::NotChecked);
        };
        let unsent = ["rev-list", "--max-count=1", "HEAD", "--not", "--remotes"];
        let Some(unsent) = self.git(folder, &unsent).await else {
            return Ok(Code::NotChecked);
        };
        if changes.trim().is_empty() && unsent.trim().is_empty() {
            Ok(Code::AllSent)
        } else {
            Err(Why::CodeToSend)
        }
    }

    async fn git(&self, folder: &str, words: &[&str]) -> Option<String> {
        let calm = ["--no-optional-locks", "-c", "core.fsmonitor=false"];
        let request = CommandRequest::new("git", calm.iter().chain(words).copied(), GIT_PATIENCE)
            .in_folder(folder);
        let result = self.runner.run(request).await;
        result.succeeded().then_some(result.stdout)
    }
}

pub fn projects_of(home: Option<&str>) -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|folder| !folder.is_empty())
        .map(PathBuf::from)
        .or_else(|| home.map(|home| Path::new(home).join(".claude")))
        .map(|claude| claude.join("projects"))
}

fn stop_what_was_asked(mover: &Mover) {
    let all = mover.arrivals.ledger().all_readable().unwrap_or_default();
    for known in all {
        if known.is_brought && matches!(known.phase, Phase::Asked | Phase::Receiving) {
            let fate = mover
                .arrivals
                .fate(&known.id, known.with, &known.agent, now());
            if fate.is_err() {
                eprintln!("bridge-host: um pedido antigo ficou por fechar.");
            }
        }
    }
}

const fn waits(why: &Why) -> bool {
    matches!(why, Why::DidNotLeave | Why::ListUnread | Why::NoClaudeHere)
}

fn again(
    known: &Crossing,
    from: MachineId,
    agent: &str,
    through: Option<MachineId>,
) -> Result<Leaving, Why> {
    let total = known
        .total
        .filter(|_| known.phase == Phase::Sent && known.with == from && known.agent == agent);
    total
        .map(|total| Leaving {
            total,
            code: known.code.unwrap_or(Code::NotChecked),
            through,
        })
        .ok_or(Why::CrossingClosed)
}

pub(super) fn theirs(
    known: Result<Option<Crossing>, LedgerError>,
    from: MachineId,
) -> Result<Crossing, Why> {
    known
        .map_err(refused)?
        .filter(|known| known.with == from)
        .ok_or(Why::CrossingClosed)
}

pub(super) const fn refused(why: LedgerError) -> Why {
    match why {
        LedgerError::OneAtATime => Why::OneAtATime,
        LedgerError::Piece(PieceError::TooMuch) => Why::TalkTooBig,
        LedgerError::Disk | LedgerError::AlreadyOpen => Why::CrossingsUnread,
        _ => Why::CrossingClosed,
    }
}

async fn weighed(talk: &Talk, code: Option<PathBuf>) -> Result<Total, Why> {
    let talk = talk.clone();
    blocking(move || weigh(&talk.file, &talk.beside, code.as_deref())).await
}

async fn blocking(
    work: impl FnOnce() -> Result<Total, BundleError> + Send + 'static,
) -> Result<Total, Why> {
    match tokio::task::spawn_blocking(work).await {
        Ok(Ok(total)) => Ok(total),
        Ok(Err(BundleError::TooBig)) => Err(Why::TalkTooBig),
        Ok(Err(BundleError::NotOurs)) => Err(Why::TalkUnpackable),
        Ok(Err(BundleError::Disk(_))) => Err(Why::TalkUnread),
        Err(_) => Err(Why::Failed),
    }
}

pub fn random_crossing() -> Option<CrossingId> {
    let mut bytes = [0; 16];
    aws_lc_rs::rand::fill(&mut bytes).ok()?;
    CrossingId::new(&bytes.map(|byte| format!("{byte:02x}")).concat())
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
