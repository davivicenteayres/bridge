use std::fs;
use std::path::Path;

use super::repo::{CodeWhy, Repo, Sha, said};
use super::snapshot::Snapshot;
use crate::crossing::home::TalkId;

const MOST_HAVES: usize = 400;

pub fn left_ref(agent: &TalkId) -> String {
    format!("refs/kiwibridge/left/{}", agent.as_str())
}

pub fn arrived_ref(agent: &TalkId) -> String {
    format!("refs/kiwibridge/arrived/{}", agent.as_str())
}

pub async fn haves(repo: &Repo) -> Result<Vec<Sha>, CodeWhy> {
    let words = [
        "for-each-ref",
        "--sort=-creatordate",
        "--format=%(objectname)",
        "refs/heads",
        "refs/remotes",
        "refs/kiwibridge",
    ];
    let mut all = Vec::new();
    for sha in repo.says(&words).await?.lines().filter_map(Sha::new) {
        if all.len() == MOST_HAVES {
            break;
        }
        if !all.contains(&sha) {
            all.push(sha);
        }
    }
    Ok(all)
}

pub async fn pack(
    repo: &Repo,
    agent: &TalkId,
    snapshot: &Snapshot,
    haves: &[Sha],
    out: &Path,
) -> Result<bool, CodeWhy> {
    let left = left_ref(agent);
    said(
        repo.git(&["update-ref", &left, snapshot.tip.as_str()])
            .await,
    )?;
    let shared = shared(repo, haves).await?;
    let mut wanted = format!("{left}\n");
    for sha in &shared {
        wanted.push('^');
        wanted.push_str(sha.as_str());
        wanted.push('\n');
    }
    let wanted = wanted.into_bytes();
    let missing = repo
        .run(
            &["rev-list", "--max-count=1", "--stdin"],
            None,
            Some(wanted.clone()),
        )
        .await;
    if said(missing)?.is_empty() {
        return Ok(false);
    }
    let out = out.to_string_lossy();
    let made = repo
        .run(
            &["bundle", "create", "--quiet", &out, "--stdin"],
            None,
            Some(wanted),
        )
        .await;
    said(made).map(|_| true)
}

pub async fn fetch(
    repo: &Repo,
    agent: &TalkId,
    snapshot: &Snapshot,
    bundle: Option<&Path>,
) -> Result<(), CodeWhy> {
    let (left, arrived) = (left_ref(agent), arrived_ref(agent));
    if let Some(bundle) = bundle {
        let wanted = format!("+{left}:{arrived}");
        let bundle = fs::canonicalize(bundle)?;
        let bundle = plain(&bundle.to_string_lossy());
        said(
            repo.git(&[
                "-c",
                "transfer.fsckObjects=true",
                "-c",
                "fetch.writeCommitGraph=false",
                "fetch",
                "--quiet",
                "--no-tags",
                "--no-recurse-submodules",
                "--no-write-fetch-head",
                &bundle,
                &wanted,
            ])
            .await,
        )?;
    } else {
        let tip = format!("{}^{{commit}}", snapshot.tip.as_str());
        let tip = repo.known(&tip).await?.ok_or(CodeWhy::NotTheSame)?;
        said(repo.git(&["update-ref", &arrived, tip.as_str()]).await)?;
    }
    let is_same = is_whole(repo, &arrived, snapshot).await?;
    if !is_same {
        said(repo.git(&["update-ref", "-d", &arrived]).await)?;
        return Err(CodeWhy::NotTheSame);
    }
    Ok(())
}

async fn is_whole(repo: &Repo, arrived: &str, snapshot: &Snapshot) -> Result<bool, CodeWhy> {
    let tip = repo.known(arrived).await?;
    let tree = repo.known(&format!("{arrived}^{{tree}}")).await?;
    let is_on_base = snapshot.tip == snapshot.base
        || repo.known(&format!("{arrived}^1")).await?.as_ref() == Some(&snapshot.base);
    Ok(tip.as_ref() == Some(&snapshot.tip) && tree.as_ref() == Some(&snapshot.tree) && is_on_base)
}

async fn shared(repo: &Repo, haves: &[Sha]) -> Result<Vec<Sha>, CodeWhy> {
    if haves.is_empty() {
        return Ok(Vec::new());
    }
    let asked: String = haves
        .iter()
        .take(MOST_HAVES)
        .flat_map(|sha| [sha.as_str(), "\n"])
        .collect();
    let words = ["cat-file", "--batch-check=%(objecttype) %(objectname)"];
    let told = said(repo.run(&words, None, Some(asked.into_bytes())).await)?;
    let commits = told.lines().filter_map(|line| line.strip_prefix("commit "));
    Ok(commits.filter_map(Sha::new).collect())
}

fn plain(path: &str) -> String {
    path.strip_prefix(r"\\?\").unwrap_or(path).to_owned()
}
