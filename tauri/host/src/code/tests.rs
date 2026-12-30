use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use bridge_core::ProcessRunner;

use super::guarded::{guarded, is_guarded};
use super::packing::{fetch, haves, left_ref, pack};
use super::placing::{
    Apart, Standing, fits_here, may_take, open_apart, place, safe_address, settle, standing, undo,
};
use super::repo::{CodeWhy, Repo, is_a_branch};
use super::snapshot::{Snapshot, changed_since, shape, take, unsaved};
use crate::crossing::home::TalkId;

struct Two(PathBuf);

impl Two {
    fn new() -> Self {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("bridge-host-code-{}-{number}", std::process::id());
        let two = Self(std::env::temp_dir().join(name));
        for folder in ["here", "crossing"] {
            fs::create_dir_all(two.at(folder)).unwrap();
        }
        two.git("here", &["init", "-q", "-b", "main"]);
        two.write("here/a.txt", "a\n");
        two.write("here/old.txt", "old\n");
        two.write("here/.gitignore", ".env\n");
        two.save("here", "first");
        two.git(".", &["clone", "-q", "here", "there"]);
        two.git("here", &["switch", "-q", "-c", "work"]);
        two
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.join(path)
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.at(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        let text = fs::read_to_string(self.at(path)).unwrap();
        text.replace("\r\n", "\n")
    }

    fn git(&self, folder: &str, words: &[&str]) -> String {
        let done = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(["-c", "commit.gpgsign=false"])
            .args(words)
            .current_dir(self.at(folder))
            .output()
            .unwrap();
        assert!(
            done.status.success(),
            "{words:?} {}",
            String::from_utf8_lossy(&done.stderr)
        );
        String::from_utf8(done.stdout).unwrap().trim().to_owned()
    }

    fn save(&self, folder: &str, says: &str) {
        self.git(folder, &["add", "-A"]);
        self.git(folder, &["commit", "-q", "-m", says]);
    }

    async fn repo(&self, folder: &str) -> Repo {
        let runner = Arc::new(ProcessRunner);
        let repo = Repo::at(runner, &self.at(folder)).await.unwrap();
        repo.unwrap()
    }

    async fn photo(&self, folder: &str) -> Result<Snapshot, CodeWhy> {
        take(&self.repo(folder).await, &self.at("scratch")).await
    }

    async fn carry(&self, from: &str, to: &str) -> Snapshot {
        let (one, other) = (self.repo(from).await, self.repo(to).await);
        let photo = self.photo(from).await.unwrap();
        let bundle = self.at("bundle");
        drop(fs::remove_file(&bundle));
        let known = haves(&other).await.unwrap();
        let has_one = pack(&one, &agent(), &photo, &known, &bundle).await.unwrap();
        let bundle = has_one.then_some(bundle.as_path());
        fetch(&other, &agent(), &photo, bundle).await.unwrap();
        photo
    }

    async fn put(&self, to: &str, photo: &Snapshot) -> Result<(), CodeWhy> {
        let other = self.repo(to).await;
        place(&other, &agent(), photo, &self.at("crossing")).await
    }

    fn state(&self, folder: &str) -> [String; 4] {
        [
            self.git(folder, &["symbolic-ref", "HEAD"]),
            self.git(folder, &["for-each-ref", "refs/heads"]),
            self.git(folder, &["status", "--porcelain"]),
            self.git(folder, &["diff", "HEAD"]),
        ]
    }

    fn work(&self) {
        self.write("here/b.txt", "b\n");
        self.save("here", "second");
        self.write("here/a.txt", "a changed\n");
        self.write("here/new/c.txt", "c\n");
        self.write("here/.env", "kept here\n");
        fs::remove_file(self.at("here/old.txt")).unwrap();
    }
}

impl Drop for Two {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn agent() -> TalkId {
    TalkId::new("11111111-2222-4333-8444-555555555555").unwrap()
}

#[tokio::test]
async fn a_photo_leaves_the_folder_and_the_branch_as_they_were() {
    let two = Two::new();
    two.work();
    two.git("here", &["add", "b.txt", "a.txt"]);
    let before = two.state("here");
    let photo = two.photo("here").await.unwrap();
    assert_eq!(two.state("here"), before);
    assert_ne!(photo.tip, photo.base);
    let repo = two.repo("here").await;
    let left = unsaved(&repo, &photo).await.unwrap();
    assert_eq!(left.new, ["new/c.txt"]);
    assert_eq!(left.others, 2);
}

#[tokio::test]
async fn the_work_arrives_as_it_was_and_what_is_ignored_stays() {
    let two = Two::new();
    two.work();
    let photo = two.carry("here", "there").await;
    two.put("there", &photo).await.unwrap();
    assert_eq!(two.git("there", &["branch", "--show-current"]), "work");
    assert_eq!(
        two.git("there", &["rev-parse", "HEAD"]),
        photo.base.as_str()
    );
    assert_eq!(two.read("there/a.txt"), "a changed\n");
    assert_eq!(two.read("there/new/c.txt"), "c\n");
    assert_eq!(two.read("there/b.txt"), "b\n");
    assert!(!two.at("there/old.txt").exists());
    assert!(!two.at("there/.env").exists());
    assert_eq!(two.photo("there").await.unwrap().tree, photo.tree);
    let there = two.repo("there").await;
    settle(&there, &agent(), &two.at("crossing")).await.unwrap();
    assert_eq!(two.git("there", &["for-each-ref", "refs/kiwibridge"]), "");
    assert_eq!(fs::read_dir(two.at("crossing")).unwrap().count(), 0);
}

#[tokio::test]
async fn it_comes_back_over_the_folder_it_left_untouched() {
    let two = Two::new();
    two.work();
    let photo = two.carry("here", "there").await;
    two.put("there", &photo).await.unwrap();
    two.write("there/a.txt", "a from there\n");
    two.write("there/d.txt", "d\n");
    two.save("there", "third");
    two.write("there/d.txt", "d changed\n");
    let back = two.carry("there", "here").await;
    two.put("here", &back).await.unwrap();
    assert_eq!(two.read("here/a.txt"), "a from there\n");
    assert_eq!(two.read("here/d.txt"), "d changed\n");
    assert_eq!(two.read("here/.env"), "kept here\n");
    assert_eq!(two.git("here", &["rev-parse", "HEAD"]), back.base.as_str());
}

#[tokio::test]
async fn it_stops_and_names_the_files_when_the_person_changed_them_meanwhile() {
    let two = Two::new();
    two.work();
    let photo = two.carry("here", "there").await;
    two.put("there", &photo).await.unwrap();
    two.write("here/new/c.txt", "mine\n");
    let here = two.repo("here").await;
    let stands = standing(&here, &agent(), &two.at("crossing")).await;
    assert_eq!(stands, Ok(Standing::Changed(vec!["new/c.txt".to_owned()])));
    let changed = changed_since(&here, &two.at("scratch"), &photo).await;
    assert_eq!(changed, Ok(Some(vec!["new/c.txt".to_owned()])));
    let before = two.state("here");
    let back = two.carry("there", "here").await;
    assert_eq!(two.put("here", &back).await, Err(CodeWhy::FolderChanged));
    assert_eq!(two.state("here"), before);
    assert_eq!(two.read("here/new/c.txt"), "mine\n");
}

#[tokio::test]
async fn it_does_not_write_over_an_ignored_file() {
    let two = Two::new();
    two.write("there/.env", "theirs\n");
    two.write("here/.gitignore", "\n");
    two.write("here/.env", "comes\n");
    two.save("here", "no longer ignored");
    let photo = two.carry("here", "there").await;
    assert_eq!(two.put("there", &photo).await, Err(CodeWhy::FolderChanged));
    assert_eq!(two.read("there/.env"), "theirs\n");
}

#[tokio::test]
async fn undoing_puts_everything_back_even_after_a_fall_midway() {
    let two = Two::new();
    two.work();
    let photo = two.carry("here", "there").await;
    let there = two.repo("there").await;
    let before = two.state("there");
    two.put("there", &photo).await.unwrap();
    undo(&there, &agent(), &two.at("crossing")).await.unwrap();
    assert_eq!(two.state("there"), before);
    assert!(two.at("there/old.txt").exists());
    assert!(!two.at("there/new/c.txt").exists());

    two.put("there", &photo).await.unwrap();
    two.write("there/a.txt", "half writ");
    fs::remove_file(two.at("there/b.txt")).unwrap();
    undo(&there, &agent(), &two.at("crossing")).await.unwrap();
    assert_eq!(two.state("there"), before);
    assert_eq!(two.read("there/a.txt"), "a\n");
    let aside = two.git("there", &["for-each-ref", "refs/kiwibridge/aside"]);
    assert!(!aside.is_empty());
    undo(&there, &agent(), &two.at("crossing")).await.unwrap();
}

#[tokio::test]
async fn a_branch_with_commits_of_its_own_or_open_elsewhere_is_refused() {
    let two = Two::new();
    two.work();
    let photo = two.carry("here", "there").await;
    let there = two.repo("there").await;
    two.git("there", &["branch", "work"]);
    may_take(&there, "work", &photo.base).await.unwrap();
    two.git("there", &["worktree", "add", "-q", "../side", "work"]);
    let taken = may_take(&there, "work", &photo.base).await;
    assert_eq!(taken, Err(CodeWhy::BranchOpenElsewhere));
    two.write("side/mine.txt", "mine\n");
    two.save("side", "mine");
    let taken = may_take(&there, "work", &photo.base).await;
    assert_eq!(taken, Err(CodeWhy::LosesCommits));
    assert_eq!(two.put("there", &photo).await, Err(CodeWhy::LosesCommits));
}

#[tokio::test]
async fn a_repo_it_cannot_carry_whole_is_refused_with_the_reason() {
    let two = Two::new();
    two.write("here/.gitattributes", "*.bin filter=lfs\n");
    two.photo("here").await.unwrap();
    two.write("here/a.bin", "big\n");
    assert_eq!(two.photo("here").await, Err(CodeWhy::Filters));
    fs::remove_file(two.at("here/.gitattributes")).unwrap();

    two.git(".", &["clone", "-q", "there", "here/inner"]);
    assert_eq!(two.photo("here").await, Err(CodeWhy::InnerRepo));
    fs::remove_dir_all(two.at("here/inner")).unwrap();

    two.write("here/.git/MERGE_HEAD", "x\n");
    assert_eq!(two.photo("here").await, Err(CodeWhy::Midway));
    fs::remove_file(two.at("here/.git/MERGE_HEAD")).unwrap();

    two.git("here", &["checkout", "-q", "--detach"]);
    assert_eq!(two.photo("here").await, Err(CodeWhy::NoBranch));
    two.write("here/sub/x", "x\n");
    let runner = Arc::new(ProcessRunner);
    let below = Repo::at(runner.clone(), &two.at("here/sub")).await;
    assert_eq!(below.err(), Some(CodeWhy::NotTheTop));
    let outside = Repo::at(runner, &two.at("crossing")).await;
    assert!(outside.unwrap().is_none());
}

#[tokio::test]
async fn a_filter_that_comes_inside_the_work_is_not_opened() {
    let two = Two::new();
    two.write("here/deep/.gitattributes", "*.nothing filter=lfs\n");
    let photo = two.carry("here", "there").await;
    let before = two.state("there");
    assert_eq!(two.put("there", &photo).await, Err(CodeWhy::Filters));
    assert_eq!(two.state("there"), before);
}

#[tokio::test]
async fn what_can_give_orders_to_claude_is_shown_with_what_it_was() {
    let two = Two::new();
    two.write("here/.claude/settings.json", "{}\n");
    two.save("here", "settings");
    let first = two.carry("here", "there").await;
    two.put("there", &first).await.unwrap();
    two.write("here/.claude/settings.json", "{\"hooks\":{}}\n");
    two.write("here/web/.mcp.json", "{\"mcpServers\":{}}\n");
    let photo = two.carry("here", "there").await;
    let there = two.repo("there").await;
    let shown = guarded(&there, Some(&first.tree), &photo.tree)
        .await
        .unwrap();
    let paths: Vec<_> = shown.changes.iter().map(|one| one.path.as_str()).collect();
    assert_eq!(paths, [".claude/settings.json", "web/.mcp.json"]);
    assert_eq!(shown.changes[0].was.as_ref().unwrap().text, "{}\n");
    assert!(shown.changes[1].was.is_none());
    let same = guarded(&there, Some(&photo.tree), &photo.tree)
        .await
        .unwrap();
    assert!(same.changes.is_empty());
    assert_eq!(same.sha256, shown.sha256);
    let other = guarded(&there, None, &first.tree).await.unwrap();
    assert_ne!(other.sha256, shown.sha256);
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_where_claude_reads_its_orders_is_refused() {
    let two = Two::new();
    std::os::unix::fs::symlink("/tmp", two.at("here/.claude")).unwrap();
    let photo = two.carry("here", "there").await;
    assert_eq!(two.put("there", &photo).await, Err(CodeWhy::LinkInClaude));
}

#[tokio::test]
async fn what_comes_from_one_that_only_receives_opens_in_a_repo_of_its_own() {
    let two = Two::new();
    two.work();
    two.git("there", &["config", "core.hooksPath", "/somewhere"]);
    let there = two.repo("there").await;
    let here = two.repo("here").await;
    let photo = two.photo("here").await.unwrap();
    let bundle = two.at("bundle");
    let known = haves(&there).await.unwrap();
    assert!(
        pack(&here, &agent(), &photo, &known, &bundle)
            .await
            .unwrap()
    );
    let (from, into) = (two.at("there"), two.at("apart"));
    let apart = |into| Apart {
        runner: Arc::new(ProcessRunner),
        from: Some(from.as_path()),
        bundle: Some(bundle.as_path()),
        into,
        address: Some("https://me:secret@example.com/a/b.git"),
    };
    let before = two.state("there");
    open_apart(&agent(), &photo, apart(&into)).await.unwrap();
    assert_eq!(two.state("there"), before);
    assert!(two.at("apart/.git").is_dir());
    assert_eq!(two.read("apart/a.txt"), "a changed\n");
    assert_eq!(two.git("apart", &["branch", "--show-current"]), "work");
    assert_eq!(two.photo("apart").await.unwrap().tree, photo.tree);
    assert_eq!(two.git("apart", &["for-each-ref", "refs/kiwibridge"]), "");
    let config = two.read("apart/.git/config");
    assert!(!config.contains("secret") && !config.contains("somewhere"));
    assert!(config.contains("https://example.com/a/b.git"));
    let again = open_apart(&agent(), &photo, apart(&into)).await;
    assert_eq!(again.err(), Some(CodeWhy::FolderTaken));
}

#[tokio::test]
async fn a_project_nobody_has_there_goes_whole() {
    let two = Two::new();
    two.work();
    let here = two.repo("here").await;
    let photo = two.photo("here").await.unwrap();
    let bundle = two.at("bundle");
    assert!(pack(&here, &agent(), &photo, &[], &bundle).await.unwrap());
    let into = two.at("made");
    let made = Apart {
        runner: Arc::new(ProcessRunner),
        from: None,
        bundle: Some(&bundle),
        into: &into,
        address: None,
    };
    open_apart(&agent(), &photo, made).await.unwrap();
    assert_eq!(two.git("made", &["rev-list", "--count", "HEAD"]), "2");
    assert_eq!(two.read("made/new/c.txt"), "c\n");
}

#[tokio::test]
async fn a_photo_that_is_not_the_one_signed_is_dropped() {
    let two = Two::new();
    two.work();
    let (here, there) = (two.repo("here").await, two.repo("there").await);
    let photo = two.photo("here").await.unwrap();
    let bundle = two.at("bundle");
    pack(&here, &agent(), &photo, &[], &bundle).await.unwrap();
    let mut other = photo.clone();
    other.tree = photo.base.clone();
    let got = fetch(&there, &agent(), &other, Some(&bundle)).await;
    assert_eq!(got, Err(CodeWhy::NotTheSame));
    assert_eq!(two.git("there", &["for-each-ref", "refs/kiwibridge"]), "");
    assert!(
        !two.git("here", &["show-ref", &left_ref(&agent())])
            .is_empty()
    );
}

#[tokio::test]
async fn the_shape_says_what_will_not_fit_elsewhere() {
    let two = Two::new();
    let here = two.repo("here").await;
    let photo = two.photo("here").await.unwrap();
    let plain = shape(&here, &photo.tree).await.unwrap();
    assert!(!plain.differ_only_in_case && !plain.not_for_windows);
    assert_eq!(plain.opened, 11);
    fits_here(plain).unwrap();
    let blob = two.git("here", &["rev-parse", "HEAD:a.txt"]);
    for (path, windows) in [("A.txt", false), ("docs/aux.md", true), ("x/com1", true)] {
        let entry = format!("100644,{blob},{path}");
        let words = ["-c", "core.protectNTFS=false", "update-index", "--add"];
        let words = [words.as_slice(), &["--cacheinfo", &entry]].concat();
        two.git("here", &words);
        let tree = two.git("here", &["write-tree"]);
        let tree = super::repo::Sha::new(&tree).unwrap();
        let shape = shape(&here, &tree).await.unwrap();
        assert!(shape.differ_only_in_case);
        assert_eq!(shape.not_for_windows, windows);
    }
}

#[test]
fn the_names_claude_reads_are_found_however_they_are_written() {
    for path in [
        ".claude/settings.json",
        "web/.Claude/hooks/x.sh",
        ".MCP.json",
        ".claude",
        ".claude./settings.json",
        "CLAUDE~1/settings.json",
        "MCP~1.JSO",
    ] {
        assert!(is_guarded(path), "{path}");
    }
    for path in [
        "claude/x",
        "docs/.mcp.json.md",
        "claude~x/a",
        ".claudeignore",
    ] {
        assert!(!is_guarded(path), "{path}");
    }
}

#[test]
fn the_address_never_carries_a_password() {
    for (address, safe) in [
        (
            "https://example.com/a.git",
            Some("https://example.com/a.git"),
        ),
        (
            "https://u:p@example.com/a.git",
            Some("https://example.com/a.git"),
        ),
        ("https://token@example.com/a", Some("https://example.com/a")),
        ("git@example.com:a/b.git", Some("git@example.com:a/b.git")),
        ("ssh://git@example.com/a", Some("ssh://git@example.com/a")),
        ("ssh://git:p@example.com/a", None),
        ("git:p@example.com:a", None),
        ("ssh://-oProxyCommand=x/a", None),
        ("-oProxy@example.com:a", None),
        ("ext::sh -c x", None),
        ("http://example.com/a", None),
        ("file:///home/a", None),
        ("/home/a", None),
        (r"C:\a", None),
        ("https://example.com/a?token=x", None),
    ] {
        assert_eq!(safe_address(address).as_deref(), safe, "{address}");
    }
}

#[test]
fn a_branch_name_is_only_a_name() {
    for name in ["main", "T1-x", "a/b.c", "ação"] {
        assert!(is_a_branch(name), "{name}");
    }
    for name in [
        "", "-x", "a..b", "a b", "a:b", "HEAD", "a//b", ".x", "a.lock", "@{1}",
    ] {
        assert!(!is_a_branch(name), "{name}");
    }
}
