use std::fs;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;

use bridge_core::CommandRunner;
use serde::{Deserialize, Serialize};

use super::moving::{Mover, refused, theirs};
use super::{Core, CoreHands, Outcome, Still, Why, go};
use crate::code::accepted;
use crate::code::apart::{Apart, address_of};
use crate::code::guarded::{Guarded, guarded};
use crate::code::packing::{fetch, haves, pack};
use crate::code::placing::{
    self, NotPlaced, Standing, branch_of, can_open, fits_here, follows, may_take, place, settle,
    standing, undo,
};
use crate::code::repo::{CodeWhy, Repo, Sha, is_a_branch};
use crate::code::snapshot::{Shape, Snapshot, shape, take, unsaved};
use crate::crossing::bundle::{PHOTO, WORK, new_folder};
use crate::crossing::home::TalkId;
use crate::crossing::ledger::KeptAside;
use crate::crossing::ledger::{Crossing, CrossingId, Landing, Phase};
use crate::order::Base64Bytes;
use crate::peers::MachineId;

const MOST_ROOTS: usize = 20;
const MOST_NEW: usize = 200;
const MOST_NEW_BYTES: usize = 24 * 1024;
const LOOKING: &str = "code-looking";

pub type Digest = Base64Bytes<32>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Offer {
    pub branch: String,
    pub base: Sha,
    pub roots: Vec<Sha>,
    pub shape: Shape,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CodeThere {
    pub folder: String,
    pub offer: Offer,
    pub seen: Sha,
    pub new: Vec<String>,
    pub more_new: usize,
    pub others: usize,
    pub guards: Digest,
    pub someone_else: bool,
    pub through: Vec<MachineId>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Room {
    pub haves: Vec<Sha>,
    pub branch: Option<Sha>,
    pub guards: Option<Digest>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Looking {
    There {
        agent: String,
    },
    Seat {
        agent: String,
    },
    Room {
        agent: String,
        landing: Landing,
        offer: Offer,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Wanted {
    pub seen: Sha,
    pub haves: Vec<Sha>,
    pub branch: Option<Sha>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted: Option<Digest>,
}

pub type Answers<'a> = Pin<Box<dyn Future<Output = bool> + Send + 'a>>;
pub type Accepts<'a> = &'a (dyn Fn(Guarded) -> Answers<'a> + Send + Sync + 'a);

#[derive(Clone, Copy)]
pub struct WithCode<'a> {
    pub seen: &'a Sha,
    pub accepts: Accepts<'a>,
}

pub(super) struct Ready {
    repo: Repo,
    snapshot: Snapshot,
    pub(super) apart: Option<Apart>,
}

impl Ready {
    async fn compared(&self, apart: &Apart) -> Result<Guarded, Why> {
        let here = apart.tree_here().await?;
        Ok(guarded(&self.repo, here.as_ref(), &self.snapshot.tree).await?)
    }
}

impl From<CodeWhy> for Why {
    fn from(why: CodeWhy) -> Self {
        match why {
            CodeWhy::NotTheTop => Self::CodeBelow,
            CodeWhy::NoBranch | CodeWhy::NoCommit => Self::CodeNoBranch,
            CodeWhy::Shallow => Self::CodeShallow,
            CodeWhy::Midway => Self::CodeMidway,
            CodeWhy::Filters => Self::CodeFilters,
            CodeWhy::HiddenChanges => Self::CodeHidden,
            CodeWhy::InnerRepo => Self::CodeInnerRepo,
            CodeWhy::OtherRepo => Self::CodeOtherRepo,
            CodeWhy::FolderChanged => Self::CodeFolderChanged,
            CodeWhy::LosesCommits => Self::CodeLosesCommits,
            CodeWhy::BranchOpenElsewhere => Self::CodeBranchElsewhere,
            CodeWhy::OddNames | CodeWhy::NamesDoNotFit => Self::CodeNames,
            CodeWhy::TooBig => Self::CodeTooBig,
            CodeWhy::LinkInClaude => Self::CodeLink,
            CodeWhy::FolderTaken => Self::CodeFolderTaken,
            CodeWhy::NotUndone => Self::CodeNotUndone,
            CodeWhy::NotTheSame | CodeWhy::Git | CodeWhy::Disk => Self::CodeUnread,
        }
    }
}

impl Mover {
    pub(super) fn code_leaving(&self, id: &CrossingId) -> Option<PathBuf> {
        let code = self.arrivals.code_of(id);
        code.join(PHOTO).is_file().then_some(code)
    }

    pub(super) fn repo_runner(&self) -> Arc<dyn CommandRunner> {
        Arc::clone(&self.runner)
    }

    async fn repo_at(&self, folder: &str) -> Result<Repo, Why> {
        let found = Repo::at(self.repo_runner(), Path::new(folder)).await?;
        found.ok_or(Why::CodeNotThere)
    }

    fn looking(&self) -> PathBuf {
        self.arrivals.ledger().folder().join(LOOKING)
    }
}

impl CoreHands {
    pub async fn code_there(&self, agent: &str) -> Result<CodeThere, Why> {
        self.0.code_there(agent).await
    }
}

impl Core {
    pub(super) async fn look_at_code(
        &self,
        from: MachineId,
        data: &str,
        still: Still<'_>,
    ) -> Result<Outcome, Why> {
        let looking = serde_json::from_str(data).map_err(|_| Why::NotUnderstood)?;
        let _turn = self.changing.lock().await;
        go(still)?;
        match looking {
            Looking::There { agent } => {
                let there = self.code_there(&agent).await?;
                Ok(Outcome::Code(Box::new(there)))
            }
            Looking::Seat { agent } => self.seat_there(&agent).await.map(Outcome::Seat),
            Looking::Room {
                agent,
                landing,
                offer,
            } => {
                let room = self.room_for(from, &agent, &landing, &offer).await;
                room.map(Outcome::Room)
            }
        }
    }

    pub(super) async fn code_there(&self, agent: &str) -> Result<CodeThere, Why> {
        let mover = self.mover()?;
        let session = self.running(agent).await?;
        let repo = mover.repo_at(&session.cwd).await?;
        let photo = take(&repo, &mover.looking()).await?;
        let left = unsaved(&repo, &photo).await?;
        let mut bytes = 0;
        let shown = left.new.iter().take(MOST_NEW).take_while(|path| {
            bytes += path.len();
            bytes <= MOST_NEW_BYTES
        });
        let new: Vec<String> = shown.cloned().collect();
        let more_new = left.new.len() - new.len();
        let mut roots = repo.roots().await?;
        roots.truncate(MOST_ROOTS);
        let folder = Path::new(&session.cwd).file_name().unwrap_or_default();
        Ok(CodeThere {
            folder: folder.to_string_lossy().into_owned(),
            guards: guarded(&repo, None, &photo.tree).await?.sha256,
            offer: Offer {
                branch: photo.branch,
                base: photo.base,
                roots,
                shape: shape(&repo, &photo.tree).await?,
            },
            seen: photo.tree,
            new,
            more_new,
            others: left.others,
            someone_else: self.someone_else_in(&session.cwd, agent).await?,
            through: mover
                .arrivals
                .ledger()
                .all_through(agent)
                .map_err(refused)?,
        })
    }

    pub(super) async fn room_for(
        &self,
        from: MachineId,
        agent: &str,
        landing: &Landing,
        offer: &Offer,
    ) -> Result<Room, Why> {
        let mover = self.mover()?;
        let agent_id = TalkId::new(agent).ok_or(Why::NotUnderstood)?;
        if !is_a_branch(&offer.branch) || offer.roots.len() > MOST_ROOTS {
            return Err(Why::NotUnderstood);
        }
        if landing.creates {
            self.shelf.new_project(landing.project.as_deref())?;
            fits_here(offer.shape)?;
            return Ok(Room::default());
        }
        let folder = self.shelf.folder_of(landing.project.as_deref())?;
        let repo = mover.repo_at(&folder).await?;
        let roots = repo.roots().await?;
        if !offer.roots.iter().any(|root| roots.contains(root)) {
            return Err(Why::CodeOtherRepo);
        }
        fits_here(offer.shape)?;
        if self.through(from, agent, landing.through)?.is_some() {
            return Ok(Room {
                haves: haves(&repo).await?,
                ..Room::default()
            });
        }
        if self.someone_else_in(&folder, agent).await? {
            return Err(Why::CodeSomeoneThere);
        }
        let stands = standing(&repo, &agent_id, mover.arrivals.ledger().folder()).await?;
        let Standing::Ready(now) = stands else {
            return Err(Why::CodeFolderChanged);
        };
        placing::is_not_elsewhere(&repo, &offer.branch).await?;
        Ok(Room {
            haves: haves(&repo).await?,
            branch: branch_of(&repo, &offer.branch).await?,
            guards: guarded(&repo, None, &now.tree)
                .await
                .ok()
                .map(|it| it.sha256),
        })
    }

    pub(super) async fn person_accepts(
        &self,
        orders: Guarded,
        roots: Option<&[Sha]>,
        accepts: Accepts<'_>,
    ) -> Result<bool, Why> {
        let mover = self.mover()?;
        let folder = mover.arrivals.ledger().folder();
        let digest = orders.sha256;
        let is_known = roots.is_some_and(|roots| accepted::is_known(folder, roots, digest));
        if orders.changes.is_empty() || is_known {
            return Ok(true);
        }
        let says = accepts(orders).await;
        if says && let Some(roots) = roots {
            accepted::remember(folder, roots, digest);
        }
        Ok(says)
    }

    pub(super) async fn everything_that_orders_claude(
        &self,
        agent: &str,
        seen: &Sha,
    ) -> Result<Guarded, Why> {
        let session = self.running(agent).await?;
        let repo = self.mover()?.repo_at(&session.cwd).await?;
        Ok(guarded(&repo, None, seen).await?)
    }

    pub(super) async fn may_leave(&self, folder: &str, wanted: &Wanted) -> Result<(), Why> {
        let mover = self.mover()?;
        let repo = mover.repo_at(folder).await?;
        photographed(&repo, &mover.looking(), wanted)
            .await
            .map(drop)
    }

    pub(super) async fn pack_code(
        &self,
        id: &CrossingId,
        agent: &str,
        folder: &str,
        wanted: &Wanted,
    ) -> Result<(), Why> {
        let mover = self.mover()?;
        let agent = TalkId::new(agent).ok_or(Why::NotFound)?;
        let repo = mover.repo_at(folder).await?;
        let photo = photographed(&repo, &mover.looking(), wanted).await?;
        let code = mover.arrivals.code_of(id);
        clear(&code)?;
        new_folder(&code).map_err(|_| Why::CodeUnread)?;
        pack(&repo, &agent, &photo, &wanted.haves, &code.join(WORK)).await?;
        let text = serde_json::to_vec(&photo).map_err(|_| Why::CodeUnread)?;
        fs::write(code.join(PHOTO), text).map_err(|_| Why::CodeUnread)
    }

    pub(super) async fn what_came(
        &self,
        from: MachineId,
        id: &CrossingId,
    ) -> Result<Option<(Guarded, Option<Vec<Sha>>)>, Why> {
        let _turn = self.changing.lock().await;
        let mover = self.mover()?;
        let known = theirs(mover.arrivals.ledger().get(id), from)?;
        self.unpacked(from, id).await?;
        let Some(ready) = self.code_in(&known).await? else {
            return Ok(None);
        };
        if let Some(apart) = &ready.apart {
            let shown = ready.compared(apart).await;
            apart.clear()?;
            return Ok(Some((shown?, None)));
        }
        let now = take(&ready.repo, &mover.looking()).await?;
        let shown = guarded(&ready.repo, Some(&now.tree), &ready.snapshot.tree).await?;
        Ok(Some((shown, Some(ready.repo.roots().await?))))
    }

    pub(super) async fn code_in(&self, known: &Crossing) -> Result<Option<Ready>, Why> {
        let mover = self.mover()?;
        let code = mover.arrivals.unpacked_of(&known.id).join("code");
        if !code.join(PHOTO).is_file() {
            return Ok(None);
        }
        let photo = fs::read(code.join(PHOTO)).map_err(|_| Why::CodeUnread)?;
        let snapshot: Snapshot = serde_json::from_slice(&photo).map_err(|_| Why::TalkUnpackable)?;
        if !is_a_branch(&snapshot.branch) {
            return Err(Why::TalkUnpackable);
        }
        let agent = TalkId::new(&known.agent).ok_or(Why::NotFound)?;
        let landing = known.landing.as_ref().ok_or(Why::CrossingClosed)?;
        let work = code.join(WORK);
        let work = work.is_file().then_some(work);
        if let Some(apart) = self.apart_of(known)? {
            if let Some(from) = &apart.from {
                mover.repo_at(&from.to_string_lossy()).await?;
            }
            let repo = apart.prepare(&agent, &snapshot, work.as_deref()).await?;
            return Ok(Some(Ready {
                repo,
                snapshot,
                apart: Some(apart),
            }));
        }
        let folder = self.shelf.folder_of(landing.project.as_deref())?;
        let repo = mover.repo_at(&folder).await?;
        fetch(&repo, &agent, &snapshot, work.as_deref()).await?;
        can_open(&repo, &snapshot.tree).await?;
        Ok(Some(Ready {
            repo,
            snapshot,
            apart: None,
        }))
    }

    fn apart_of(&self, known: &Crossing) -> Result<Option<Apart>, Why> {
        let Some(landing) = &known.landing else {
            return Ok(None);
        };
        let (from, into) = if landing.creates {
            (None, self.shelf.made_for(landing.project.as_deref())?)
        } else if landing.through.is_some() {
            let from = PathBuf::from(self.shelf.folder_of(landing.project.as_deref())?);
            let name = from
                .file_name()
                .ok_or(Why::ProjectOutside)?
                .to_string_lossy();
            let short = known.id.as_str().get(..8).ok_or(Why::NotUnderstood)?;
            let into = from.with_file_name(format!("{name}-{short}"));
            (Some(from), into)
        } else {
            return Ok(None);
        };
        Ok(Some(Apart {
            runner: self.mover()?.repo_runner(),
            from,
            into,
            crossing: known.id.as_str().to_owned(),
            takes_address: landing.through.is_none(),
        }))
    }

    pub(super) fn folder_for(&self, known: &Crossing) -> Result<String, Why> {
        let landing = known.landing.as_ref().ok_or(Why::CrossingClosed)?;
        let listed = self.shelf.folder_of(landing.project.as_deref());
        let Some(apart) = self.apart_of(known)?.filter(|_| known.has_code) else {
            return listed;
        };
        if apart.into.is_dir() {
            return Ok(apart.into.to_string_lossy().into_owned());
        }
        listed
            .ok()
            .filter(|_| landing.creates)
            .ok_or(Why::CodeFolderGone)
    }

    pub(super) async fn place_code(
        &self,
        known: &Crossing,
        ready: &Ready,
        accepted: Option<Digest>,
    ) -> Result<(), Why> {
        if let Some(apart) = &ready.apart {
            let shown = ready.compared(apart).await;
            let is_accepted = shown
                .as_ref()
                .is_ok_and(|shown| shown.changes.is_empty() || accepted == Some(shown.sha256));
            if !is_accepted {
                apart.clear()?;
                return Err(shown.err().unwrap_or(Why::CodeNotAccepted));
            }
            let noted = self.mover()?.arrivals.ledger().has_code(&known.id);
            if noted.is_err() {
                apart.clear()?;
                return Err(Why::CrossingsUnread);
            }
            return Ok(apart.open(&ready.repo, &ready.snapshot).await?);
        }
        let mover = self.mover()?;
        let agent = TalkId::new(&known.agent).ok_or(Why::NotFound)?;
        let folder = ready.repo.folder().to_string_lossy();
        if self.someone_else_in(&folder, &known.agent).await? {
            return Err(Why::CodeSomeoneThere);
        }
        let crossing = mover.arrivals.ledger().folder_of(&known.id);
        let Standing::Ready(now) = standing(&ready.repo, &agent, &crossing).await? else {
            return Err(Why::CodeFolderChanged);
        };
        may_take(&ready.repo, &ready.snapshot.branch, &ready.snapshot.base).await?;
        let shown = guarded(&ready.repo, Some(&now.tree), &ready.snapshot.tree).await?;
        if !shown.changes.is_empty() && accepted != Some(shown.sha256) {
            return Err(Why::CodeNotAccepted);
        }
        let placed = place(&ready.repo, &agent, &ready.snapshot, &crossing).await;
        placed.map_err(|NotPlaced { why, kept_aside }| {
            self.is_kept_aside(&known.id, &ready.repo, kept_aside);
            why.into()
        })
    }

    pub(super) async fn take_code_back(&self, known: &Crossing) -> Result<(), Why> {
        if let Some(apart) = self.apart_of(known)? {
            if !apart.take_back().await? {
                eprintln!("bridge-host: a pasta nova de uma mudança foi mexida, e ficou lá.");
            }
            return Ok(());
        }
        let mover = self.mover()?;
        let crossing = mover.arrivals.ledger().folder_of(&known.id);
        let Some(folder) = placing::folder_in(&crossing)? else {
            return Ok(());
        };
        let agent = TalkId::new(&known.agent).ok_or(Why::NotFound)?;
        let repo = Repo::new(mover.repo_runner(), &folder);
        let kept = undo(&repo, &agent, &crossing).await?;
        self.is_kept_aside(&known.id, &repo, kept);
        Ok(())
    }

    pub(super) async fn code_stays(&self, known: &Crossing) -> Result<(), Why> {
        if let Some(apart) = self.apart_of(known)? {
            let creates = known.landing.as_ref().filter(|it| it.creates);
            if apart.is_in_place()
                && let Some(project) = creates.and_then(|it| it.project.as_deref())
                && !self.shelf.keep_project(project, &apart.into)
            {
                eprintln!("bridge-host: não consegui pôr o projeto novo na lista.");
            }
            return Ok(apart.settle()?);
        }
        let mover = self.mover()?;
        let crossing = mover.arrivals.ledger().folder_of(&known.id);
        let Some(folder) = placing::folder_in(&crossing)? else {
            return Ok(());
        };
        let agent = TalkId::new(&known.agent).ok_or(Why::NotFound)?;
        let repo = Repo::new(mover.repo_runner(), &folder);
        Ok(settle(&repo, &agent, &crossing).await?)
    }

    pub(super) async fn finish_code(&self) {
        let _turn = self.changing.lock().await;
        let Ok(mover) = self.mover() else { return };
        for known in mover.arrivals.ledger().all_readable().unwrap_or_default() {
            let ended = match known.phase {
                Phase::Dead | Phase::Receiving | Phase::Asked => self.take_code_back(&known).await,
                Phase::Arrived | Phase::GaveWay => self.code_stays(&known).await,
                _ => Ok(()),
            };
            if ended.is_err() {
                eprintln!("bridge-host: o código de uma mudança ficou por arrumar.");
            }
        }
    }

    fn is_kept_aside(&self, id: &CrossingId, repo: &Repo, commit: Option<Sha>) {
        let Some(commit) = commit else { return };
        let folder = repo.folder().to_string_lossy().into_owned();
        eprintln!(
            "bridge-host: uma cópia do código ficou em {}.",
            commit.as_str()
        );
        let kept = KeptAside { folder, commit };
        let written = self
            .mover()
            .map(|mover| mover.arrivals.ledger().kept_aside(id, Some(kept)));
        if !matches!(written, Ok(Ok(()))) {
            eprintln!("bridge-host: não consegui anotar essa cópia.");
        }
    }

    async fn someone_else_in(&self, folder: &str, agent: &str) -> Result<bool, Why> {
        let sessions = self.sessions().await?;
        let real = |path: &str| fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path));
        let folder = real(folder);
        Ok(sessions.iter().any(|one| {
            one.is_alive()
                && one.session_id.as_deref() != Some(agent)
                && real(&one.cwd).starts_with(&folder)
        }))
    }
}

async fn photographed(repo: &Repo, scratch: &Path, wanted: &Wanted) -> Result<Snapshot, Why> {
    let mut photo = take(repo, scratch).await?;
    if wanted.haves.is_empty() {
        photo.address = address_of(repo).await?;
    }
    follows(repo, wanted.branch.as_ref(), &photo.base).await?;
    let words = [
        "diff-tree",
        "-r",
        "-z",
        "--no-renames",
        "--name-only",
        "--diff-filter=A",
        wanted.seen.as_str(),
        photo.tree.as_str(),
    ];
    if !repo.paths(&words).await?.is_empty() {
        return Err(Why::CodeNewFiles);
    }
    if let Some(accepted) = wanted.accepted
        && guarded(repo, None, &photo.tree).await?.sha256 != accepted
    {
        return Err(Why::CodeNotAccepted);
    }
    Ok(photo)
}

fn clear(folder: &Path) -> Result<(), Why> {
    match fs::remove_dir_all(folder) {
        Err(why) if why.kind() != std::io::ErrorKind::NotFound => Err(Why::CodeUnread),
        _ => Ok(()),
    }
}
