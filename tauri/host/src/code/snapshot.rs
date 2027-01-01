use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::repo::{CodeWhy, Entry, Repo, Sha, folded, is_a_branch, parts, said};

const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Snapshot {
    pub branch: String,
    pub base: Sha,
    pub tip: Sha,
    pub tree: Sha,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unsaved {
    pub new: Vec<String>,
    pub others: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Shape {
    pub opened: u64,
    pub differ_only_in_case: bool,
    pub not_for_windows: bool,
}

pub async fn take(repo: &Repo, scratch: &Path) -> Result<Snapshot, CodeWhy> {
    let head = repo.git(&["symbolic-ref", "-q", "--short", "HEAD"]).await;
    let branch = said(head).map_err(|_| CodeWhy::NoBranch)?;
    if !is_a_branch(&branch) {
        return Err(CodeWhy::NoBranch);
    }
    let base = repo.known("HEAD^{commit}").await?;
    let base = base.ok_or(CodeWhy::NoCommit)?;
    if repo
        .says(&["rev-parse", "--is-shallow-repository"])
        .await?
        .as_str()
        != "false"
    {
        return Err(CodeWhy::Shallow);
    }
    is_settled(repo).await?;
    nothing_hidden(repo).await?;
    no_filters(repo).await?;
    let tree = tree_of(repo, scratch).await?;
    if repo.entries(&tree).await?.iter().any(Entry::is_inner_repo) {
        return Err(CodeWhy::InnerRepo);
    }
    let tip = if tree == repo.sha("HEAD^{tree}").await? {
        base.clone()
    } else {
        committed(repo, &tree, &base, &branch).await?
    };
    Ok(Snapshot {
        branch,
        base,
        tip,
        tree,
        address: None,
    })
}

pub async fn unsaved(repo: &Repo, snapshot: &Snapshot) -> Result<Unsaved, CodeWhy> {
    let (base, tip) = (snapshot.base.as_str(), snapshot.tip.as_str());
    let listed = |filter: &'static str| {
        let words = [
            "diff-tree",
            "-r",
            "-z",
            "--no-renames",
            "--name-only",
            filter,
            base,
            tip,
        ];
        async move { repo.paths(&words).await }
    };
    Ok(Unsaved {
        new: listed("--diff-filter=A").await?,
        others: listed("--diff-filter=a").await?.len(),
    })
}

pub async fn changed_since(
    repo: &Repo,
    scratch: &Path,
    before: &Snapshot,
) -> Result<Option<Vec<String>>, CodeWhy> {
    let now = take(repo, scratch).await?;
    if now.tree != before.tree {
        let words = [
            "diff-tree",
            "-r",
            "-z",
            "--no-renames",
            "--name-only",
            before.tree.as_str(),
            now.tree.as_str(),
        ];
        return repo.paths(&words).await.map(Some);
    }
    let is_there = now.branch == before.branch && now.base == before.base;
    Ok((!is_there).then(Vec::new))
}

pub async fn shape(repo: &Repo, tree: &Sha) -> Result<Shape, CodeWhy> {
    let entries = repo.entries(tree).await?;
    let mut seen = BTreeMap::new();
    let mut shape = Shape::default();
    for entry in &entries {
        shape.opened = shape.opened.saturating_add(entry.bytes);
        let ends = entry.path.match_indices('/').map(|(at, _)| at);
        for end in ends.chain([entry.path.len()]) {
            let name = entry.path.get(..end).unwrap_or_default();
            let known = seen.entry(folded(name)).or_insert(name);
            shape.differ_only_in_case |= *known != name;
        }
        shape.not_for_windows |= !entry.path.split('/').all(fits_windows);
    }
    Ok(shape)
}

pub fn fits_windows(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().trim_end();
    let stem = stem.to_ascii_lowercase();
    let numbered = ["com", "lpt"].iter().any(|port| {
        let rest = stem.strip_prefix(port);
        rest.is_some_and(|rest| rest.chars().count() == 1 && rest.chars().all(char::is_numeric))
    });
    !numbered
        && !RESERVED.contains(&stem.as_str())
        && !name.ends_with(['.', ' '])
        && !name.contains(['<', '>', ':', '"', '|', '?', '*', '\\'])
        && !name.chars().any(char::is_control)
}

pub(super) fn copy_index(from: &Path, to: &Path) -> io::Result<()> {
    let written = fs::metadata(from)?.modified()?;
    fs::copy(from, to)?;
    File::options().write(true).open(to)?.set_modified(written)
}

pub(super) async fn tree_of(repo: &Repo, scratch: &Path) -> Result<Sha, CodeWhy> {
    tree_with(repo, scratch, &[]).await
}

pub(super) async fn tree_with(
    repo: &Repo,
    scratch: &Path,
    ignored_too: &[String],
) -> Result<Sha, CodeWhy> {
    let index = repo.path_of("index").await?;
    match copy_index(&index, scratch) {
        Err(why) if why.kind() == io::ErrorKind::NotFound => {}
        copied => copied?,
    }
    let written = async {
        said(repo.run(&["add", "-A"], Some(scratch), None).await)?;
        let (inner, ours): (Vec<&String>, Vec<&String>) = ignored_too
            .iter()
            .partition(|path| is_in_an_inner_repo(repo.folder(), path));
        for path in inner {
            keep_as_it_is(repo, scratch, path).await?;
        }
        if !ours.is_empty() {
            let words = [
                "--literal-pathspecs",
                "add",
                "-f",
                "--pathspec-from-file=-",
                "--pathspec-file-nul",
            ];
            let ours: Vec<&str> = ours.into_iter().map(String::as_str).collect();
            let paths = ours.join("\0").into_bytes();
            said(repo.run(&words, Some(scratch), Some(paths)).await)?;
        }
        said(repo.run(&["write-tree"], Some(scratch), None).await)
    }
    .await;
    fs::remove_file(scratch)?;
    Sha::new(&written?).ok_or(CodeWhy::Git)
}

fn is_in_an_inner_repo(folder: &Path, path: &str) -> bool {
    let inside = Path::new(path).ancestors().skip(1);
    let mut above = inside.filter(|it| !it.as_os_str().is_empty());
    above.any(|it| fs::symlink_metadata(folder.join(it).join(".git")).is_ok())
}

async fn keep_as_it_is(repo: &Repo, scratch: &Path, path: &str) -> Result<(), CodeWhy> {
    if !fs::symlink_metadata(repo.folder().join(path))?.is_file() {
        return Err(CodeWhy::InnerRepo);
    }
    let content = said(repo.git(&["hash-object", "-w", "--", path]).await)?;
    let entry = format!("100644,{content},{path}");
    let words = ["update-index", "--add", "--replace", "--cacheinfo", &entry];
    said(repo.run(&words, Some(scratch), None).await).map(drop)
}

pub(super) async fn committed(
    repo: &Repo,
    tree: &Sha,
    base: &Sha,
    branch: &str,
) -> Result<Sha, CodeWhy> {
    let commit = said(
        repo.git(&[
            "-c",
            "user.name=Bridge",
            "-c",
            "user.email=bridge@kiwi.invalid",
            "commit-tree",
            tree.as_str(),
            "-p",
            base.as_str(),
            "-m",
            "kiwibridge: trabalho por gravar",
            "-m",
            branch,
        ])
        .await,
    )?;
    Sha::new(&commit).ok_or(CodeWhy::Git)
}

async fn is_settled(repo: &Repo) -> Result<(), CodeWhy> {
    for name in [
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "rebase-merge",
        "rebase-apply",
    ] {
        if fs::symlink_metadata(repo.path_of(name).await?).is_ok() {
            return Err(CodeWhy::Midway);
        }
    }
    if repo.paths(&["ls-files", "-u", "-z"]).await?.is_empty() {
        Ok(())
    } else {
        Err(CodeWhy::Midway)
    }
}

async fn nothing_hidden(repo: &Repo) -> Result<(), CodeWhy> {
    let listed = repo.paths(&["ls-files", "-v", "-z"]).await?;
    let is_hidden = |line: &String| line.starts_with(|tag: char| tag == 'S' || tag.is_lowercase());
    if listed.iter().any(is_hidden) {
        Err(CodeWhy::HiddenChanges)
    } else {
        Ok(())
    }
}

async fn no_filters(repo: &Repo) -> Result<(), CodeWhy> {
    let words = ["ls-files", "-z", "-c", "-o", "--exclude-standard"];
    let paths = repo.paths(&words).await?;
    if paths.is_empty() {
        return Ok(());
    }
    let mut asked = paths.join("\0");
    asked.push('\0');
    let words = ["check-attr", "-z", "--stdin", "filter"];
    let told = repo.run(&words, None, Some(asked.into_bytes())).await;
    if !told.succeeded() {
        return Err(CodeWhy::Git);
    }
    let told: Vec<&str> = parts(&told.stdout).collect();
    let is_plain = |one: &[&str]| matches!(one, [_, _, "unspecified" | "unset"]);
    if told.chunks(3).all(is_plain) {
        Ok(())
    } else {
        Err(CodeWhy::Filters)
    }
}
