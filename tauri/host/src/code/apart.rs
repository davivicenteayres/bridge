use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{fs, io};

use bridge_core::CommandRunner;

use super::guarded::guarded;
use super::packing::fetch;
use super::placing::{SCRATCH, can_open, safe_address};
use super::repo::{CodeWhy, Repo, Sha, said};
use super::snapshot::{Snapshot, tree_of};
use crate::crossing::home::TalkId;

const MARK: &str = "kiwibridge-crossing";
const HERE: &str = "refs/kiwibridge/here";

pub struct Apart {
    pub runner: Arc<dyn CommandRunner>,
    pub from: Option<PathBuf>,
    pub into: PathBuf,
    pub crossing: String,
    pub takes_address: bool,
}

impl Apart {
    fn beside(&self) -> Result<PathBuf, CodeWhy> {
        let parent = self.into.parent().ok_or(CodeWhy::FolderTaken)?;
        Ok(parent.join(format!(".kiwibridge-{}", self.crossing)))
    }

    fn mark(folder: &Path) -> PathBuf {
        folder.join(".git").join(MARK)
    }

    fn came(&self) -> Option<Sha> {
        let kept = fs::read_to_string(Self::mark(&self.into)).ok()?;
        let (crossing, tree) = kept.split_once('\n')?;
        (crossing == self.crossing).then(|| Sha::new(tree))?
    }

    pub fn is_in_place(&self) -> bool {
        self.came().is_some()
    }

    pub fn clear(&self) -> Result<(), CodeWhy> {
        remove(&self.beside()?)
    }

    pub async fn tree_here(&self) -> Result<Option<Sha>, CodeWhy> {
        let Some(from) = &self.from else {
            return Ok(None);
        };
        let from = Repo::new(Arc::clone(&self.runner), from);
        from.known("HEAD^{tree}").await
    }

    async fn address(&self, told: Option<&str>) -> Result<Option<String>, CodeWhy> {
        match &self.from {
            Some(from) => address_of(&Repo::new(Arc::clone(&self.runner), from)).await,
            None => Ok(told.filter(|_| self.takes_address).and_then(safe_address)),
        }
    }

    pub async fn prepare(
        &self,
        agent: &TalkId,
        snapshot: &Snapshot,
        bundle: Option<&Path>,
    ) -> Result<Repo, CodeWhy> {
        if fs::symlink_metadata(&self.into).is_ok() {
            return Err(CodeWhy::FolderTaken);
        }
        let beside = self.beside()?;
        remove(&beside)?;
        fs::create_dir(&beside)?;
        let repo = Repo::new(Arc::clone(&self.runner), &beside);
        let prepared = self.filled(&repo, agent, snapshot, bundle).await;
        if prepared.is_err() {
            remove(&beside)?;
        }
        prepared.map(|()| repo)
    }

    async fn filled(
        &self,
        repo: &Repo,
        agent: &TalkId,
        snapshot: &Snapshot,
        bundle: Option<&Path>,
    ) -> Result<(), CodeWhy> {
        said(repo.git(&["init", "--quiet", "--template="]).await)?;
        if let Some(from) = &self.from {
            let every = format!("+refs/*:{HERE}/*");
            let words = [
                "fetch",
                "--quiet",
                "--no-tags",
                "--no-recurse-submodules",
                "--no-write-fetch-head",
                &from.to_string_lossy(),
                &every,
            ];
            said(repo.git(&words).await)?;
        }
        fetch(repo, agent, snapshot, bundle).await?;
        can_open(repo, &snapshot.tree).await?;
        guarded(repo, None, &snapshot.tree).await.map(drop)
    }

    pub async fn open(&self, repo: &Repo, snapshot: &Snapshot) -> Result<(), CodeWhy> {
        let opened = self.opened(repo, snapshot).await;
        if opened.is_err() {
            remove(repo.folder())?;
        }
        opened
    }

    async fn opened(&self, repo: &Repo, snapshot: &Snapshot) -> Result<(), CodeWhy> {
        if let Some(address) = self.address(snapshot.address.as_deref()).await? {
            said(repo.git(&["remote", "add", "origin", &address]).await)?;
        }
        let branch = format!("refs/heads/{}", snapshot.branch);
        for words in [
            ["read-tree", "-m", "-u", snapshot.tree.as_str()].as_slice(),
            &["update-ref", &branch, snapshot.base.as_str()],
            &["symbolic-ref", "HEAD", &branch],
        ] {
            said(repo.git(words).await)?;
        }
        if photographed(repo).await? != snapshot.tree {
            return Err(CodeWhy::NotTheSame);
        }
        let here = ["for-each-ref", "--format=%(refname)", "refs/kiwibridge"];
        let drops: String = repo
            .says(&here)
            .await?
            .lines()
            .map(|name| format!("delete {name}\n"))
            .collect();
        let dropped = repo.run(&["update-ref", "--stdin"], None, Some(drops.into_bytes()));
        said(dropped.await)?;
        let mark = format!("{}\n{}", self.crossing, snapshot.tree.as_str());
        fs::write(Self::mark(repo.folder()), mark)?;
        if fs::symlink_metadata(&self.into).is_ok() {
            return Err(CodeWhy::FolderTaken);
        }
        Ok(fs::rename(repo.folder(), &self.into)?)
    }

    pub async fn take_back(&self) -> Result<bool, CodeWhy> {
        self.clear()?;
        let Some(came) = self.came() else {
            return Ok(true);
        };
        let repo = Repo::new(Arc::clone(&self.runner), &self.into);
        if photographed(&repo).await.is_ok_and(|now| now == came) {
            remove(&self.into)?;
            return Ok(true);
        }
        self.settle()?;
        Ok(false)
    }

    pub fn settle(&self) -> Result<(), CodeWhy> {
        if self.is_in_place() {
            fs::remove_file(Self::mark(&self.into))?;
        }
        Ok(())
    }
}

pub async fn address_of(repo: &Repo) -> Result<Option<String>, CodeWhy> {
    let asked = repo.git(&["config", "--get", "remote.origin.url"]).await;
    match asked.exit_code {
        0 if !asked.timed_out => Ok(safe_address(asked.stdout.trim())),
        1 => Ok(None),
        _ => Err(CodeWhy::Git),
    }
}

async fn photographed(repo: &Repo) -> Result<Sha, CodeWhy> {
    tree_of(repo, &repo.folder().join(".git").join(SCRATCH)).await
}

fn remove(folder: &Path) -> Result<(), CodeWhy> {
    match fs::remove_dir_all(folder) {
        Err(why) if why.kind() != io::ErrorKind::NotFound => Err(why.into()),
        _ => Ok(()),
    }
}
