use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use bridge_core::{CommandRequest, CommandResult, CommandRunner, Secret};
use serde::{Deserialize, Serialize};

const PATIENCE: Duration = Duration::from_secs(120);
const LONGEST_BRANCH: usize = 200;
const CALM: [&str; 14] = [
    "--no-optional-locks",
    "-c",
    "core.fsmonitor=false",
    "-c",
    "core.hooksPath=.git/kb-no-hooks",
    "-c",
    "core.safecrlf=false",
    "-c",
    "core.longpaths=true",
    "-c",
    "submodule.recurse=false",
    "-c",
    "gc.auto=0",
    "--literal-pathspecs",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CodeWhy {
    NotTheTop,
    NoBranch,
    NoCommit,
    Shallow,
    Midway,
    Filters,
    HiddenChanges,
    InnerRepo,
    OddNames,
    OtherRepo,
    FolderChanged,
    LosesCommits,
    BranchOpenElsewhere,
    NamesDoNotFit,
    TooBig,
    NotTheSame,
    LinkInClaude,
    FolderTaken,
    NotUndone,
    Git,
    Disk,
}

impl From<io::Error> for CodeWhy {
    fn from(_: io::Error) -> Self {
        Self::Disk
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Sha(String);

impl Sha {
    pub fn new(text: &str) -> Option<Self> {
        let is_one = text.len() == 40
            && text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        is_one.then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Sha {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text).ok_or("not a commit")
    }
}

impl From<Sha> for String {
    fn from(sha: Sha) -> Self {
        sha.0
    }
}

pub fn is_a_branch(name: &str) -> bool {
    let is_plain = |character: char| {
        !character.is_control()
            && !character.is_whitespace()
            && !matches!(character, '~' | '^' | ':' | '?' | '*' | '[' | '\\')
    };
    !name.is_empty()
        && name.len() <= LONGEST_BRANCH
        && name != "HEAD"
        && name != "@"
        && !name.starts_with('-')
        && !name.ends_with('.')
        && !name.contains("..")
        && !name.contains("@{")
        && name.chars().all(is_plain)
        && name
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.') && !part.ends_with(".lock"))
}

pub struct Entry {
    pub mode: String,
    pub sha: Sha,
    pub bytes: u64,
    pub path: String,
}

impl Entry {
    pub fn is_link(&self) -> bool {
        self.mode == "120000"
    }

    pub fn is_inner_repo(&self) -> bool {
        self.mode == "160000"
    }
}

#[derive(Clone)]
pub struct Repo {
    runner: Arc<dyn CommandRunner>,
    folder: PathBuf,
}

impl Repo {
    pub fn new(runner: Arc<dyn CommandRunner>, folder: &Path) -> Self {
        Self {
            runner,
            folder: folder.to_owned(),
        }
    }

    pub async fn at(
        runner: Arc<dyn CommandRunner>,
        folder: &Path,
    ) -> Result<Option<Self>, CodeWhy> {
        let is_inside = folder
            .ancestors()
            .any(|above| fs::symlink_metadata(above.join(".git")).is_ok());
        if !is_inside {
            return Ok(None);
        }
        let repo = Self::new(runner, folder);
        if !repo.says(&["rev-parse", "--show-prefix"]).await?.is_empty() {
            return Err(CodeWhy::NotTheTop);
        }
        Ok(Some(repo))
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub async fn git(&self, words: &[&str]) -> CommandResult {
        self.run(words, None, None).await
    }

    pub async fn run(
        &self,
        words: &[&str],
        index: Option<&Path>,
        stdin: Option<Vec<u8>>,
    ) -> CommandResult {
        let mut request = self.request(words);
        if let Some(index) = index {
            let index = Secret::new(index.to_string_lossy());
            request = request.with_env("GIT_INDEX_FILE", index);
        }
        if let Some(stdin) = stdin {
            request = request.with_stdin(stdin);
        }
        self.runner.run(request).await
    }

    pub async fn reading(&self, words: &[&str], file: &Path, skipping: u64) -> CommandResult {
        let request = self.request(words).with_stdin_from(file, skipping);
        self.runner.run(request).await
    }

    fn request(&self, words: &[&str]) -> CommandRequest {
        let words = CALM.iter().chain(words).copied();
        CommandRequest::new("git", words, PATIENCE)
            .in_folder(self.folder.to_string_lossy())
            .with_env("GIT_TERMINAL_PROMPT", Secret::new("0"))
            .with_env("LC_ALL", Secret::new("C"))
            .expecting([1, 128])
            .hiding_its_output()
    }

    pub async fn says(&self, words: &[&str]) -> Result<String, CodeWhy> {
        said(self.git(words).await)
    }

    pub async fn sha(&self, what: &str) -> Result<Sha, CodeWhy> {
        self.known(what).await?.ok_or(CodeWhy::Git)
    }

    pub async fn known(&self, what: &str) -> Result<Option<Sha>, CodeWhy> {
        let found = self
            .git(&["rev-parse", "--quiet", "--verify", "--end-of-options", what])
            .await;
        if found.succeeded() {
            return Sha::new(found.stdout.trim()).map(Some).ok_or(CodeWhy::Git);
        }
        if found.exit_code == 1 && !found.timed_out {
            return Ok(None);
        }
        Err(CodeWhy::Git)
    }

    pub async fn is_before(&self, one: &Sha, other: &Sha) -> Result<bool, CodeWhy> {
        let asked = self
            .git(&["merge-base", "--is-ancestor", one.as_str(), other.as_str()])
            .await;
        match asked.exit_code {
            0 if !asked.timed_out => Ok(true),
            1 => Ok(false),
            _ => Err(CodeWhy::Git),
        }
    }

    pub async fn path_of(&self, name: &str) -> Result<PathBuf, CodeWhy> {
        let path = self.says(&["rev-parse", "--git-path", name]).await?;
        Ok(self.folder.join(path))
    }

    pub async fn entries(&self, tree: &Sha) -> Result<Vec<Entry>, CodeWhy> {
        let listed = self
            .git(&["ls-tree", "-r", "-l", "-z", "--full-tree", tree.as_str()])
            .await;
        if !listed.succeeded() {
            return Err(CodeWhy::Git);
        }
        parts(&listed.stdout)
            .map(|line| entry(line).ok_or(CodeWhy::OddNames))
            .collect()
    }

    pub async fn paths(&self, words: &[&str]) -> Result<Vec<String>, CodeWhy> {
        let listed = self.git(words).await;
        if !listed.succeeded() {
            return Err(CodeWhy::Git);
        }
        if listed.stdout.contains('\u{fffd}') {
            return Err(CodeWhy::OddNames);
        }
        Ok(parts(&listed.stdout).map(str::to_owned).collect())
    }

    pub async fn roots(&self) -> Result<Vec<Sha>, CodeWhy> {
        let listed = self.says(&["rev-list", "--max-parents=0", "HEAD"]).await?;
        listed
            .lines()
            .map(|line| Sha::new(line.trim()).ok_or(CodeWhy::Git))
            .collect()
    }
}

pub fn folded(name: &str) -> String {
    name.to_lowercase().replace('ſ', "s").replace('ß', "ss")
}

pub fn said(result: CommandResult) -> Result<String, CodeWhy> {
    if result.succeeded() {
        Ok(result.stdout.trim_end_matches(['\r', '\n']).to_owned())
    } else {
        Err(CodeWhy::Git)
    }
}

pub fn parts(text: &str) -> impl Iterator<Item = &str> {
    text.split('\0').filter(|part| !part.is_empty())
}

fn entry(line: &str) -> Option<Entry> {
    let (about, path) = line.split_once('\t')?;
    if path.contains('\u{fffd}') {
        return None;
    }
    let mut about = about.split_ascii_whitespace();
    let mode = about.next()?.to_owned();
    let _kind = about.next()?;
    let sha = Sha::new(about.next()?)?;
    let bytes = about.next()?.parse().unwrap_or(0);
    Some(Entry {
        mode,
        sha,
        bytes,
        path: path.to_owned(),
    })
}
