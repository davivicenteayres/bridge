use std::collections::BTreeMap;

use aws_lc_rs::digest::{Context, SHA256};
use serde::{Deserialize, Serialize};

use super::repo::{CodeWhy, Entry, Repo, Sha, folded};
use crate::order::Base64Bytes;

const MOST_SHOWN: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    pub path: String,
    pub was: Option<Shown>,
    pub now: Option<Shown>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Shown {
    pub text: String,
    pub is_cut: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Guarded {
    pub sha256: Base64Bytes<32>,
    pub changes: Vec<Change>,
}

impl Change {
    pub fn sides(&mut self) -> impl Iterator<Item = &mut Shown> {
        self.was.iter_mut().chain(self.now.iter_mut())
    }
}

impl Shown {
    pub fn cut(&mut self, most: usize) {
        let mut end = most.min(self.text.len());
        while !self.text.is_char_boundary(end) {
            end -= 1;
        }
        self.is_cut |= end < self.text.len();
        self.text.truncate(end);
    }
}

type Found = BTreeMap<String, (String, Sha)>;

pub async fn guarded(repo: &Repo, here: Option<&Sha>, comes: &Sha) -> Result<Guarded, CodeWhy> {
    let was = match here {
        Some(tree) => found(repo.entries(tree).await?),
        None => Found::new(),
    };
    let entries = repo.entries(comes).await?;
    if entries
        .iter()
        .any(|entry| is_guarded(&entry.path) && entry.is_link())
    {
        return Err(CodeWhy::LinkInClaude);
    }
    let now = found(entries);
    let mut changes = Vec::new();
    for path in was
        .keys()
        .chain(now.keys().filter(|path| !was.contains_key(*path)))
    {
        let (before, after) = (was.get(path), now.get(path));
        if before != after {
            changes.push(Change {
                path: path.clone(),
                was: shown(repo, before).await?,
                now: shown(repo, after).await?,
            });
        }
    }
    Ok(Guarded {
        sha256: sum(repo, &now).await?,
        changes,
    })
}

pub fn is_guarded(path: &str) -> bool {
    let path = folded(path);
    let mut names = path.split('/');
    names.any(|name| {
        let name = name.trim_end_matches(['.', ' ']);
        matches!(name, ".claude" | ".mcp.json") || is_short_for_one(name)
    })
}

fn is_short_for_one(name: &str) -> bool {
    let number = name
        .strip_prefix("claude~")
        .or_else(|| name.strip_prefix("mcp~")?.strip_suffix(".jso"));
    number.is_some_and(|number| {
        !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
    })
}

fn found(entries: Vec<Entry>) -> Found {
    entries
        .into_iter()
        .filter(|entry| is_guarded(&entry.path))
        .map(|entry| (entry.path, (entry.mode, entry.sha)))
        .collect()
}

async fn shown(repo: &Repo, one: Option<&(String, Sha)>) -> Result<Option<Shown>, CodeWhy> {
    let Some((_, sha)) = one else {
        return Ok(None);
    };
    let mut shown = Shown {
        text: blob(repo, sha).await?,
        is_cut: false,
    };
    shown.cut(MOST_SHOWN);
    Ok(Some(shown))
}

async fn sum(repo: &Repo, all: &Found) -> Result<Base64Bytes<32>, CodeWhy> {
    let mut context = Context::new(&SHA256);
    let mut add = |part: &str| {
        context.update(&(part.len() as u64).to_be_bytes());
        context.update(part.as_bytes());
    };
    for (path, (mode, sha)) in all {
        add(path);
        add(mode);
        add(sha.as_str());
        add(&blob(repo, sha).await?);
    }
    let digest = context.finish();
    <[u8; 32]>::try_from(digest.as_ref())
        .map(Base64Bytes)
        .map_err(|_| CodeWhy::Git)
}

pub(super) async fn blob(repo: &Repo, sha: &Sha) -> Result<String, CodeWhy> {
    let read = repo.git(&["cat-file", "blob", sha.as_str()]).await;
    if read.succeeded() {
        Ok(read.stdout)
    } else {
        Err(CodeWhy::Git)
    }
}
