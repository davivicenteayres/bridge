use std::collections::BTreeMap;

use aws_lc_rs::digest::{Context, SHA256};
use serde::{Deserialize, Serialize};

use super::repo::{CodeWhy, Entry, Repo, Sha, folded};
use crate::order::Base64Bytes;

const MOST_SHOWN: usize = 64 * 1024;
const MOST_COMPARED: usize = 4_000_000;
const AROUND: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Added,
    Removed,
    Edited,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sign {
    Comes,
    Goes,
    Stays,
    Skips,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Line {
    pub sign: Sign,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    pub path: String,
    pub kind: Kind,
    pub lines: Vec<Line>,
    pub come: usize,
    pub go: usize,
    pub is_cut: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Guarded {
    pub sha256: Base64Bytes<32>,
    pub changes: Vec<Change>,
}

impl Change {
    fn of(path: &str, kind: Kind, lines: Vec<Line>) -> Self {
        let count = |sign| lines.iter().filter(|line| line.sign == sign).count();
        let mut change = Self {
            path: path.to_owned(),
            kind,
            come: count(Sign::Comes),
            go: count(Sign::Goes),
            lines,
            is_cut: false,
        };
        change.cut(MOST_SHOWN);
        change
    }

    pub fn cut(&mut self, most: usize) {
        let mut left = most;
        let mut kept = 0;
        for line in &mut self.lines {
            let mut end = left.min(line.text.len());
            while !line.text.is_char_boundary(end) {
                end -= 1;
            }
            let is_whole = end == line.text.len();
            line.text.truncate(end);
            if !is_whole {
                kept += usize::from(end > 0);
                self.is_cut = true;
                break;
            }
            kept += 1;
            left -= end;
        }
        self.lines.truncate(kept);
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
            changes.push(change(repo, path, before, after).await?);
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

async fn change(
    repo: &Repo,
    path: &str,
    was: Option<&(String, Sha)>,
    now: Option<&(String, Sha)>,
) -> Result<Change, CodeWhy> {
    let (kind, lines) = match (was, now) {
        (Some((_, was)), Some((_, now))) if was == now => (Kind::Edited, Vec::new()),
        (Some((_, was)), Some((_, now))) => {
            let (was, now) = (blob(repo, was).await?, blob(repo, now).await?);
            (Kind::Edited, different(&was, &now))
        }
        (Some((_, was)), None) => (Kind::Removed, all(&blob(repo, was).await?, Sign::Goes)),
        (None, Some((_, now))) => (Kind::Added, all(&blob(repo, now).await?, Sign::Comes)),
        (None, None) => (Kind::Edited, Vec::new()),
    };
    Ok(Change::of(path, kind, lines))
}

fn all(text: &str, sign: Sign) -> Vec<Line> {
    lines_of(text)
        .into_iter()
        .map(|it| line(sign, it))
        .collect()
}

fn line(sign: Sign, text: &str) -> Line {
    Line {
        sign,
        text: text.trim_end_matches('\n').to_owned(),
    }
}

fn lines_of(text: &str) -> Vec<&str> {
    text.split_inclusive('\n').collect()
}

fn different(was: &str, now: &str) -> Vec<Line> {
    let (was, now) = (lines_of(was), lines_of(now));
    let starts = same(was.iter().zip(&now));
    let (was_left, now_left) = (&was[starts..], &now[starts..]);
    let ends = same(was_left.iter().rev().zip(now_left.iter().rev()));
    let was_middle = &was_left[..was_left.len() - ends];
    let now_middle = &now_left[..now_left.len() - ends];
    let mut every: Vec<Line> = Vec::with_capacity(was.len() + now.len());
    every.extend(was[..starts].iter().map(|it| line(Sign::Stays, it)));
    every.extend(compared(was_middle, now_middle));
    let tail = &was_left[was_left.len() - ends..];
    every.extend(tail.iter().map(|it| line(Sign::Stays, it)));
    near_a_change(every)
}

fn same<'a>(pairs: impl Iterator<Item = (&'a &'a str, &'a &'a str)>) -> usize {
    pairs.take_while(|(was, now)| was == now).count()
}

fn compared(was: &[&str], now: &[&str]) -> Vec<Line> {
    let wide = now.len() + 1;
    let mut lines = Vec::new();
    let (mut at, mut to) = (0, 0);
    if was.len().saturating_mul(now.len()) <= MOST_COMPARED {
        let mut common = vec![0_u32; (was.len() + 1) * wide];
        for row in (0..was.len()).rev() {
            for column in (0..now.len()).rev() {
                common[row * wide + column] = if was[row] == now[column] {
                    common[(row + 1) * wide + column + 1] + 1
                } else {
                    common[(row + 1) * wide + column].max(common[row * wide + column + 1])
                };
            }
        }
        while at < was.len() && to < now.len() {
            if was[at] == now[to] {
                lines.push(line(Sign::Stays, was[at]));
                at += 1;
                to += 1;
            } else if common[(at + 1) * wide + to] >= common[at * wide + to + 1] {
                lines.push(line(Sign::Goes, was[at]));
                at += 1;
            } else {
                lines.push(line(Sign::Comes, now[to]));
                to += 1;
            }
        }
    }
    lines.extend(was[at..].iter().map(|it| line(Sign::Goes, it)));
    lines.extend(now[to..].iter().map(|it| line(Sign::Comes, it)));
    lines
}

fn near_a_change(every: Vec<Line>) -> Vec<Line> {
    let changes = |line: &Line| matches!(line.sign, Sign::Comes | Sign::Goes);
    let mut is_near = vec![false; every.len()];
    for (at, _) in every.iter().enumerate().filter(|(_, it)| changes(it)) {
        let last = (at + AROUND + 1).min(every.len());
        is_near[at.saturating_sub(AROUND)..last].fill(true);
    }
    let mut kept: Vec<Line> = Vec::new();
    for (it, is_near) in every.into_iter().zip(is_near) {
        if is_near {
            kept.push(it);
        } else if kept.last().is_none_or(|last| last.sign != Sign::Skips) {
            kept.push(line(Sign::Skips, ""));
        }
    }
    kept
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
