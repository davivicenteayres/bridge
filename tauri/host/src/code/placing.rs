use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bridge_core::CommandRunner;
use serde::{Deserialize, Serialize};

use super::guarded::{blob, guarded};
use super::packing::{arrived_ref, fetch, left_ref};
use super::repo::{CodeWhy, Repo, Sha, folded, said};
use super::snapshot::{Shape, Snapshot, committed, shape, take, tree_of};
use crate::crossing::home::TalkId;

pub const MAX_OPENED: u64 = 4 * 1024 * 1024 * 1024;
const JOURNAL: &str = "code-before.json";
const INDEX: &str = "code-index";
const SCRATCH: &str = "code-scratch";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Before {
    folder: PathBuf,
    on: String,
    branch: String,
    branch_was: Option<Sha>,
    tree: Sha,
    comes: Sha,
    had_index: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotPlaced {
    pub why: CodeWhy,
    pub kept_aside: Option<String>,
}

impl From<CodeWhy> for NotPlaced {
    fn from(why: CodeWhy) -> Self {
        Self {
            why,
            kept_aside: None,
        }
    }
}

impl From<io::Error> for NotPlaced {
    fn from(why: io::Error) -> Self {
        CodeWhy::from(why).into()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    Ready(Snapshot),
    Changed(Vec<String>),
}

pub async fn standing(repo: &Repo, agent: &TalkId, crossing: &Path) -> Result<Standing, CodeWhy> {
    let now = take(repo, &crossing.join(SCRATCH)).await?;
    if now.tip == now.base {
        return Ok(Standing::Ready(now));
    }
    let left = left_ref(agent);
    let mut against = now.base.clone();
    if let Some(tip) = repo.known(&left).await? {
        let base = repo.known(&format!("{left}^1")).await?;
        let tree = repo.sha(&format!("{left}^{{tree}}")).await?;
        let about = ["log", "-1", "--no-show-signature", "--format=%b", &left];
        let is_there = base.as_ref() == Some(&now.base) && repo.says(&about).await? == now.branch;
        if tree == now.tree && is_there {
            return Ok(Standing::Ready(now));
        }
        if base.as_ref() == Some(&now.base) {
            against = tip;
        }
    }
    let words = [
        "diff-tree",
        "-r",
        "-z",
        "--no-renames",
        "--name-only",
        against.as_str(),
        now.tip.as_str(),
    ];
    repo.paths(&words).await.map(Standing::Changed)
}

pub async fn may_take(repo: &Repo, branch: &str, base: &Sha) -> Result<(), CodeWhy> {
    follows(repo, branch_of(repo, branch).await?.as_ref(), base).await?;
    is_not_elsewhere(repo, branch).await
}

pub async fn branch_of(repo: &Repo, branch: &str) -> Result<Option<Sha>, CodeWhy> {
    repo.known(&format!("refs/heads/{branch}")).await
}

pub async fn follows(repo: &Repo, was: Option<&Sha>, base: &Sha) -> Result<(), CodeWhy> {
    let Some(was) = was.filter(|was| *was != base) else {
        return Ok(());
    };
    let is_known = repo.known(&format!("{}^{{commit}}", was.as_str())).await?;
    if is_known.is_some() && repo.is_before(was, base).await? {
        Ok(())
    } else {
        Err(CodeWhy::LosesCommits)
    }
}

pub fn fits_here(shape: Shape) -> Result<(), CodeWhy> {
    if shape.opened > MAX_OPENED {
        return Err(CodeWhy::TooBig);
    }
    let ignores_case = cfg!(any(windows, target_os = "macos"));
    if (ignores_case && shape.differ_only_in_case) || (cfg!(windows) && shape.not_for_windows) {
        return Err(CodeWhy::NamesDoNotFit);
    }
    Ok(())
}

pub async fn can_open(repo: &Repo, tree: &Sha) -> Result<(), CodeWhy> {
    let entries = repo.entries(tree).await?;
    if entries.iter().any(|entry| entry.is_inner_repo()) {
        return Err(CodeWhy::InnerRepo);
    }
    for entry in &entries {
        let name = entry.path.rsplit('/').next().unwrap_or_default();
        if name.eq_ignore_ascii_case(".gitattributes")
            && (entry.is_link() || asks_for_a_filter(&blob(repo, &entry.sha).await?))
        {
            return Err(CodeWhy::Filters);
        }
    }
    fits_here(shape(repo, tree).await?)
}

pub async fn place(
    repo: &Repo,
    agent: &TalkId,
    snapshot: &Snapshot,
    crossing: &Path,
) -> Result<(), NotPlaced> {
    let Standing::Ready(now) = standing(repo, agent, crossing).await? else {
        return Err(CodeWhy::FolderChanged.into());
    };
    may_take(repo, &snapshot.branch, &snapshot.base).await?;
    can_open(repo, &snapshot.tree).await?;
    guarded(repo, Some(&now.tree), &snapshot.tree).await?;
    nothing_in_the_way(repo, &now.tree, &snapshot.tree).await?;
    let index = repo.path_of("index").await?;
    let had_index = index.exists();
    if had_index {
        fs::copy(&index, crossing.join(INDEX))?;
    }
    let before = Before {
        folder: repo.folder().to_owned(),
        on: now.branch,
        branch: snapshot.branch.clone(),
        branch_was: repo
            .known(&format!("refs/heads/{}", snapshot.branch))
            .await?,
        tree: now.tree,
        comes: snapshot.tree.clone(),
        had_index,
    };
    write_down(crossing, &before)?;
    match put(repo, snapshot, &before, crossing).await {
        Ok(()) => Ok(()),
        Err(why) => Err(NotPlaced {
            why,
            kept_aside: undo(repo, agent, crossing).await?,
        }),
    }
}

pub fn folder_in(crossing: &Path) -> Result<Option<PathBuf>, CodeWhy> {
    Ok(written(crossing)?.map(|before| before.folder))
}

pub async fn undo(repo: &Repo, agent: &TalkId, crossing: &Path) -> Result<Option<String>, CodeWhy> {
    let Some(before) = written(crossing)? else {
        return Ok(None);
    };
    let kept = undone(repo, agent, crossing, &before)
        .await
        .map_err(|_| CodeWhy::NotUndone)?;
    forget(crossing)?;
    Ok(kept)
}

pub async fn settle(repo: &Repo, agent: &TalkId, crossing: &Path) -> Result<(), CodeWhy> {
    for name in [arrived_ref(agent), left_ref(agent)] {
        said(repo.git(&["update-ref", "-d", &name]).await)?;
    }
    forget(crossing)
}

pub struct Apart<'a> {
    pub runner: Arc<dyn CommandRunner>,
    pub from: Option<&'a Path>,
    pub bundle: Option<&'a Path>,
    pub into: &'a Path,
    pub address: Option<&'a str>,
}

pub async fn open_apart(
    agent: &TalkId,
    snapshot: &Snapshot,
    apart: Apart<'_>,
) -> Result<Repo, CodeWhy> {
    match fs::create_dir(apart.into) {
        Err(why) if why.kind() == io::ErrorKind::AlreadyExists => {
            return Err(CodeWhy::FolderTaken);
        }
        made => made?,
    }
    let repo = Repo::new(Arc::clone(&apart.runner), apart.into);
    let opened = opened(&repo, agent, snapshot, &apart).await;
    if let Err(why) = opened {
        fs::remove_dir_all(apart.into)?;
        return Err(why);
    }
    Ok(repo)
}

async fn opened(
    repo: &Repo,
    agent: &TalkId,
    snapshot: &Snapshot,
    apart: &Apart<'_>,
) -> Result<(), CodeWhy> {
    said(repo.git(&["init", "--quiet", "--template="]).await)?;
    if let Some(from) = apart.from {
        said(
            repo.git(&[
                "fetch",
                "--quiet",
                "--no-tags",
                "--no-recurse-submodules",
                "--no-write-fetch-head",
                &from.to_string_lossy(),
                "+refs/*:refs/kiwibridge/here/*",
            ])
            .await,
        )?;
    }
    fetch(repo, agent, snapshot, apart.bundle).await?;
    can_open(repo, &snapshot.tree).await?;
    guarded(repo, None, &snapshot.tree).await?;
    if let Some(address) = apart.address.and_then(safe_address) {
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
    let scratch = apart.into.join(".git").join(SCRATCH);
    if tree_of(repo, &scratch).await? != snapshot.tree {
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
    said(dropped.await).map(drop)
}

pub fn safe_address(address: &str) -> Option<String> {
    let is_odd = |character: char| {
        character.is_control() || character.is_whitespace() || matches!(character, '?' | '#')
    };
    if address.chars().any(is_odd) {
        return None;
    }
    if let Some(rest) = address.strip_prefix("https://") {
        let (place, path) = rest.split_once('/')?;
        let host = place.rsplit('@').next()?;
        return is_a_host(host).then(|| format!("https://{host}/{path}"));
    }
    if let Some(rest) = address.strip_prefix("ssh://") {
        let (place, _) = rest.split_once('/')?;
        return is_without_a_password(place).then(|| address.to_owned());
    }
    if address.contains("://") {
        return None;
    }
    let (place, path) = address.split_once(':')?;
    let (user, host) = place.split_once('@')?;
    let is_short = is_a_user(user) && is_a_host(host) && !path.is_empty() && !path.contains('@');
    is_short.then(|| address.to_owned())
}

fn is_without_a_password(place: &str) -> bool {
    match place.split_once('@') {
        Some((user, host)) => is_a_user(user) && is_a_host(host),
        None => is_a_host(place),
    }
}

fn is_a_user(user: &str) -> bool {
    !user.is_empty()
        && !user.starts_with('-')
        && user
            .chars()
            .all(|one| one.is_ascii_alphanumeric() || matches!(one, '-' | '_' | '.'))
}

fn is_a_host(host: &str) -> bool {
    !host.is_empty()
        && !host.starts_with('-')
        && host
            .chars()
            .all(|one| one.is_ascii_alphanumeric() || matches!(one, '-' | '.' | ':' | '[' | ']'))
}

fn asks_for_a_filter(attributes: &str) -> bool {
    attributes.lines().any(|line| {
        let mut words = line.split_ascii_whitespace().skip(1);
        words.any(|word| word == "filter" || word.starts_with("filter="))
    })
}

pub async fn is_not_elsewhere(repo: &Repo, branch: &str) -> Result<(), CodeWhy> {
    let here = fs::canonicalize(repo.folder())?;
    let wanted = format!("branch refs/heads/{branch}");
    let listed = repo.says(&["worktree", "list", "--porcelain"]).await?;
    for one in listed.replace("\r\n", "\n").split("\n\n") {
        let mut lines = one.lines();
        let folder = lines.next().and_then(|line| line.strip_prefix("worktree "));
        if lines.any(|line| line == wanted)
            && folder.is_none_or(|folder| fs::canonicalize(folder).ok().as_ref() != Some(&here))
        {
            return Err(CodeWhy::BranchOpenElsewhere);
        }
    }
    Ok(())
}

async fn nothing_in_the_way(repo: &Repo, now: &Sha, comes: &Sha) -> Result<(), CodeWhy> {
    let entries = repo.entries(now).await?;
    let known: BTreeSet<String> = entries.iter().map(|entry| folded(&entry.path)).collect();
    let words = [
        "diff-tree",
        "-r",
        "-z",
        "--no-renames",
        "--name-only",
        "--diff-filter=A",
        now.as_str(),
        comes.as_str(),
    ];
    for path in repo.paths(&words).await? {
        let mut place = repo.folder().to_owned();
        let mut name = String::new();
        for part in path.split('/') {
            place.push(part);
            name.push_str(part);
            let is_last = name.len() == path.len();
            if !known.contains(&folded(&name))
                && fs::symlink_metadata(&place).is_ok_and(|it| is_last || !it.is_dir())
            {
                return Err(CodeWhy::FolderChanged);
            }
            name.push('/');
        }
    }
    Ok(())
}

async fn put(
    repo: &Repo,
    snapshot: &Snapshot,
    before: &Before,
    crossing: &Path,
) -> Result<(), CodeWhy> {
    said(repo.git(&["read-tree", before.tree.as_str()]).await)?;
    refresh(repo).await?;
    let (was, comes) = (before.tree.as_str(), snapshot.tree.as_str());
    said(repo.git(&["read-tree", "-m", "-u", was, comes]).await)?;
    let branch = format!("refs/heads/{}", snapshot.branch);
    let old = before.branch_was.as_ref().map_or(NOBODY, Sha::as_str);
    let moved = ["update-ref", &branch, snapshot.base.as_str(), old];
    said(repo.git(&moved).await)?;
    said(repo.git(&["symbolic-ref", "HEAD", &branch]).await)?;
    if tree_of(repo, &crossing.join(SCRATCH)).await? == snapshot.tree {
        Ok(())
    } else {
        Err(CodeWhy::NotTheSame)
    }
}

const NOBODY: &str = "0000000000000000000000000000000000000000";

async fn refresh(repo: &Repo) -> Result<(), CodeWhy> {
    let refreshed = repo.git(&["update-index", "-q", "--refresh"]).await;
    if refreshed.timed_out || !matches!(refreshed.exit_code, 0 | 1) {
        return Err(CodeWhy::Git);
    }
    Ok(())
}

async fn undone(
    repo: &Repo,
    agent: &TalkId,
    crossing: &Path,
    before: &Before,
) -> Result<Option<String>, CodeWhy> {
    let mut aside = None;
    let found = tree_of(repo, &crossing.join(SCRATCH)).await?;
    if found != before.tree && found != before.comes {
        let base = repo.sha("HEAD^{commit}").await?;
        let kept = committed(repo, &found, &base, &before.branch).await?;
        let kept = kept.as_str();
        let name = format!("refs/kiwibridge/aside/{}/{kept}", agent.as_str());
        said(repo.git(&["update-ref", &name, kept]).await)?;
        aside = Some(name);
    }
    said(repo.git(&["read-tree", before.comes.as_str()]).await)?;
    let back = ["read-tree", "--reset", "-u", before.tree.as_str()];
    said(repo.git(&back).await)?;
    let on = format!("refs/heads/{}", before.on);
    said(repo.git(&["symbolic-ref", "HEAD", &on]).await)?;
    let branch = format!("refs/heads/{}", before.branch);
    let restored = match &before.branch_was {
        Some(was) => repo.git(&["update-ref", &branch, was.as_str()]).await,
        None => repo.git(&["update-ref", "-d", &branch]).await,
    };
    said(restored)?;
    if before.had_index {
        let index = repo.path_of("index").await?;
        let beside = index.with_extension("kiwibridge");
        fs::copy(crossing.join(INDEX), &beside)?;
        fs::rename(&beside, &index)?;
    } else {
        said(repo.git(&["read-tree", "HEAD"]).await)?;
    }
    refresh(repo).await?;
    Ok(aside)
}

fn write_down(crossing: &Path, before: &Before) -> Result<(), CodeWhy> {
    let beside = crossing.join(format!("{JOURNAL}.new"));
    let mut file = File::create(&beside)?;
    let text = serde_json::to_vec(before).map_err(|_| CodeWhy::Disk)?;
    file.write_all(&text)?;
    file.sync_all()?;
    Ok(fs::rename(&beside, crossing.join(JOURNAL))?)
}

fn written(crossing: &Path) -> Result<Option<Before>, CodeWhy> {
    match fs::read(crossing.join(JOURNAL)) {
        Ok(text) => serde_json::from_slice(&text)
            .map(Some)
            .map_err(|_| CodeWhy::NotUndone),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(why) => Err(why.into()),
    }
}

fn forget(crossing: &Path) -> Result<(), CodeWhy> {
    for name in [JOURNAL, INDEX] {
        match fs::remove_file(crossing.join(name)) {
            Err(why) if why.kind() != io::ErrorKind::NotFound => return Err(why.into()),
            _ => {}
        }
    }
    Ok(())
}
