use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bridge_core::session_end;
use bridge_core::sessions::{Session, SessionResume, Status, Woken};
use bridge_core::{CommandRequest, CommandRunner};
use serde::{Deserialize, Serialize};

use super::{Core, Outcome, Still, Why, go, held};
use crate::crossing::arrival::Arrivals;
use crate::crossing::bundle::{BundleError, Total, pack, weigh};
use crate::crossing::home::{Home, Talk, TalkId};
use crate::crossing::ledger::{Crossing, CrossingId, LedgerError, Phase, Proof};
use crate::peers::MachineId;
use crate::process::is_gone;

const LOOK_EVERY: Duration = Duration::from_millis(200);
const LOOKS: usize = 150;
const GIT_PATIENCE: Duration = Duration::from_secs(20);

pub type IsGone = Box<dyn Fn(i64) -> bool + Send + Sync>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Moving {
    Give(Giving),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Giving {
    pub crossing: CrossingId,
    pub agent: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Following {
    Release { crossing: CrossingId, total: Total },
    Back { crossing: CrossingId },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Leaving {
    pub total: Total,
    pub code: Code,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Code {
    AllSent,
    NotChecked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Followed {
    Released { still_listed: bool },
    Back,
    BackAsleep,
}

pub struct Mover {
    pub arrivals: Arc<Arrivals>,
    pub is_gone: IsGone,
    pub runner: Arc<dyn CommandRunner>,
}

pub enum Moves {
    Off,
    Unread,
    On(Mover),
}

impl Core {
    pub(super) async fn move_agent(
        &self,
        from: MachineId,
        data: &str,
        still: Still<'_>,
    ) -> Result<Outcome, Why> {
        let Moving::Give(giving) = serde_json::from_str(data).map_err(|_| Why::NotUnderstood)?;
        let _turn = self.changing.lock().await;
        go(still)?;
        self.give(from, &giving, still).await.map(Outcome::Leaving)
    }

    pub(super) async fn follow(
        &self,
        from: MachineId,
        data: &str,
        still: Still<'_>,
    ) -> Result<Outcome, Why> {
        let following = serde_json::from_str(data).map_err(|_| Why::NotUnderstood)?;
        let _turn = self.changing.lock().await;
        go(still)?;
        let followed = match following {
            Following::Release { crossing, total } => self.release(from, &crossing, total).await,
            Following::Back { crossing } => self.back(from, &crossing).await,
        };
        followed.map(Outcome::Followed)
    }

    pub(super) async fn turn_on_what_never_left(&self) {
        let _turn = self.changing.lock().await;
        let Ok(mover) = self.mover() else { return };
        let Ok(all) = mover.arrivals.ledger().all() else {
            return;
        };
        for known in all.iter().filter(|known| known.phase == Phase::Paused) {
            let _asleep = self.never_left(known).await.is_err();
        }
    }

    pub(super) fn is_moving(&self, agent: &str) -> Result<bool, Why> {
        match &self.moves {
            Moves::Off => Ok(false),
            Moves::Unread => Err(Why::CrossingsUnread),
            Moves::On(mover) => mover.arrivals.ledger().holds(agent).map_err(refused),
        }
    }

    fn mover(&self) -> Result<&Mover, Why> {
        match &self.moves {
            Moves::On(mover) => Ok(mover),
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
            return again(&known, from, &giving.agent);
        }
        let session = self.running(&giving.agent).await?;
        match session.status {
            Some(Status::Idle) => {}
            Some(Status::Waiting) => return Err(Why::NeedsAnswer),
            _ => return Err(Why::Busy),
        }
        let seat = session_end::seat_of(&self.kiwi, &session).await;
        if seat.map_err(|_| Why::SeatsUnread)?.is_some() {
            return Err(Why::HasSeat);
        }
        if held(&self.waiting).count(&giving.agent) > 0 {
            return Err(Why::MessagesWaiting);
        }
        let code = mover.code_of(&session.cwd).await?;
        let talk = TalkId::new(&giving.agent).ok_or(Why::NotFound)?;
        let talk = mover.arrivals.home().find(&talk);
        let talk = talk.map_err(|_| Why::TalkUnread)?.ok_or(Why::TalkUnread)?;
        weighed(&talk).await?;
        go(still)?;
        ledger
            .paused(id, from, &giving.agent, now())
            .map_err(refused)?;
        let packed = self.stop_and_pack(mover, id, &session, &talk).await;
        let left = packed.and_then(|total| {
            go(still)?;
            ledger.weighed(id, from, total).map_err(refused)?;
            ledger.sent(id, from, now()).map_err(refused)?;
            Ok(Leaving { total, code })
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
        id: &CrossingId,
        session: &Session,
        talk: &Talk,
    ) -> Result<Total, Why> {
        let short = session.short_id.as_deref().ok_or(Why::NotFound)?;
        let pid = session.pid.ok_or(Why::NotRunning)?;
        self.sessions.stop(short).await.map_err(|_| Why::Failed)?;
        let mut looks = 0;
        while !(mover.is_gone)(pid) {
            looks += 1;
            if looks > LOOKS {
                return Err(Why::DidNotLeave);
            }
            tokio::time::sleep(LOOK_EVERY).await;
        }
        let (talk, out) = (talk.clone(), mover.arrivals.leaving_of(id));
        blocking(move || pack(&talk.file, &talk.beside, &out)).await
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
        if known.phase != Phase::Released {
            if known.phase != Phase::Sent || known.total != Some(total) {
                return Err(Why::CrossingClosed);
            }
            let talk = TalkId::new(&known.agent).ok_or(Why::TalkUnread)?;
            let talk = mover.arrivals.home().find(&talk);
            let talk = talk.map_err(|_| Why::TalkUnread)?.ok_or(Why::TalkUnread)?;
            if self
                .listed(&known.agent)
                .await?
                .is_some_and(|one| one.is_alive())
            {
                return Err(Why::StillRunning);
            }
            if weighed(&talk).await? != total {
                return Err(Why::TalkChanged);
            }
        }
        ledger.release(id, from, total, now()).map_err(refused)?;
        mover.arrivals.drop_leaving(id);
        let listed = self.listed(&known.agent).await.ok().flatten();
        let still_listed = match listed.and_then(|session| session.short_id) {
            Some(short) => self.sessions.remove(&short).await.is_err(),
            None => false,
        };
        Ok(Followed::Released { still_listed })
    }

    async fn back(&self, from: MachineId, id: &CrossingId) -> Result<Followed, Why> {
        let mover = self.mover()?;
        let ledger = mover.arrivals.ledger();
        let known = theirs(ledger.get(id), from)?;
        ledger
            .back(id, from, Some(Proof::NeverArrives), now())
            .map_err(refused)?;
        mover.arrivals.drop_leaving(id);
        Ok(self.turn_on(&known.agent).await)
    }

    async fn never_left(&self, known: &Crossing) -> Result<(), Why> {
        let mover = self.mover()?;
        mover.arrivals.drop_leaving(&known.id);
        let turned = self.turn_on(&known.agent).await;
        mover
            .arrivals
            .ledger()
            .back(&known.id, known.with, None, now())
            .map_err(refused)?;
        match turned {
            Followed::BackAsleep => Err(Why::StoppedNotBack),
            _ => Ok(()),
        }
    }

    async fn turn_on(&self, agent: &str) -> Followed {
        let request = SessionResume {
            session_id: agent.to_owned(),
            folder: None,
            message: None,
            options: Vec::new(),
            name: None,
        };
        match self.sessions.wake(&request).await {
            Ok(Woken::Back(started)) if !started.is_copy() => Followed::Back,
            Ok(Woken::AlreadyRunning(_)) => Followed::Back,
            _ => Followed::BackAsleep,
        }
    }

    async fn listed(&self, agent: &str) -> Result<Option<Session>, Why> {
        let list = self.sessions.list().await;
        if list.problem.is_some() {
            return Err(Why::ListUnread);
        }
        let mut sessions = list.sessions.into_iter();
        Ok(sessions.find(|session| session.session_id.as_deref() == Some(agent)))
    }
}

impl Moves {
    pub fn here(crossings: &Path, home: Option<&str>, runner: Arc<dyn CommandRunner>) -> Self {
        let opened = projects_of(home)
            .and_then(|projects| Arrivals::open(crossings, Home::at(projects), now()).ok());
        opened.map_or(Self::Unread, |arrivals| {
            Self::On(Mover {
                arrivals: Arc::new(arrivals),
                is_gone: Box::new(is_gone),
                runner,
            })
        })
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

fn again(known: &Crossing, from: MachineId, agent: &str) -> Result<Leaving, Why> {
    let total = known
        .total
        .filter(|_| known.phase == Phase::Sent && known.with == from && known.agent == agent);
    total
        .map(|total| Leaving {
            total,
            code: Code::NotChecked,
        })
        .ok_or(Why::CrossingClosed)
}

fn theirs(known: Result<Option<Crossing>, LedgerError>, from: MachineId) -> Result<Crossing, Why> {
    known
        .map_err(refused)?
        .filter(|known| known.with == from)
        .ok_or(Why::CrossingClosed)
}

const fn refused(why: LedgerError) -> Why {
    match why {
        LedgerError::OneAtATime => Why::OneAtATime,
        LedgerError::Disk | LedgerError::AlreadyOpen => Why::CrossingsUnread,
        _ => Why::CrossingClosed,
    }
}

async fn weighed(talk: &Talk) -> Result<Total, Why> {
    let talk = talk.clone();
    blocking(move || weigh(&talk.file, &talk.beside)).await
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

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
