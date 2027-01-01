use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use bridge_core::ProcessRunner;

use super::apart::Apart;
use super::guarded::{Kind, Sign, guarded, is_guarded};
use super::packing::{fetch, haves, left_ref, pack};
use super::placing::{
    Standing, branch_of, fits_here, follows, may_take, place, safe_address, settle, standing, undo,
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

    fn write_at_once(&self, path: &str, text: &str) {
        let (folder, _) = path.split_once('/').unwrap();
        let (file, index) = (self.at(path), self.at(folder).join(".git/index"));
        self.git(folder, &["config", "core.trustctime", "false"]);
        let written = fs::metadata(&file).unwrap().modified().unwrap();
        self.write(path, text);
        for one in [file, index] {
            let one = fs::File::options().write(true).open(one).unwrap();
            one.set_modified(written).unwrap();
        }
    }

    fn apart(&self, into: &str, from: Option<&str>) -> Apart {
        Apart {
            runner: Arc::new(ProcessRunner),
            from: from.map(|from| self.at(from)),
            into: self.at(into),
            crossing: "a".repeat(32),
            takes_address: true,
        }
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
        let placed = place(&other, &agent(), photo, &self.at("crossing")).await;
        placed.map_err(|not| not.why)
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
    let kept = undo(&there, &agent(), &two.at("crossing")).await.unwrap();
    assert_eq!(two.state("there"), before);
    assert_eq!(two.read("there/a.txt"), "a\n");
    let half = format!("{}:a.txt", kept.unwrap().as_str());
    assert_eq!(two.git("there", &["show", &half]), "half writ");
    undo(&there, &agent(), &two.at("crossing")).await.unwrap();
}

#[tokio::test]
async fn undoing_keeps_what_git_ignores_and_the_undoing_would_write_over() {
    let two = Two::new();
    two.write("here/.env", "first\n");
    two.git("here", &["add", "-f", ".env"]);
    two.save("here", "second");
    two.git("there", &["pull", "-q", "origin", "work:main"]);
    two.git("here", &["rm", "-q", ".env"]);
    two.write("here/sub/.env", "comes\n");
    two.git("here", &["add", "-f", "sub/.env"]);
    let photo = two.carry("here", "there").await;
    let there = two.repo("there").await;
    two.put("there", &photo).await.unwrap();
    two.write("there/.env", "written meanwhile\n");
    two.write("there/sub/.env", "changed meanwhile\n");
    two.git("there", &["reset", "-q"]);
    let kept = undo(&there, &agent(), &two.at("crossing")).await.unwrap();
    assert_eq!(two.read("there/.env"), "first\n");
    let kept = kept.expect("somebody wrote in the folder");
    for (path, text) in [
        (".env", "written meanwhile"),
        ("sub/.env", "changed meanwhile"),
    ] {
        let mine = format!("{}:{path}", kept.as_str());
        assert_eq!(two.git("there", &["show", &mine]), text);
    }
}

#[cfg(unix)]
#[tokio::test]
async fn undoing_goes_past_a_folder_that_became_a_link_and_leaves_what_is_behind_it() {
    let two = Two::new();
    two.write("here/sub/one.txt", "one\n");
    let photo = two.carry("here", "there").await;
    let there = two.repo("there").await;
    let before = two.state("there");
    two.put("there", &photo).await.unwrap();
    two.write("outside/one.txt", "not of the project\n");
    fs::remove_dir_all(two.at("there/sub")).unwrap();
    std::os::unix::fs::symlink(two.at("outside"), two.at("there/sub")).unwrap();
    let kept = undo(&there, &agent(), &two.at("crossing")).await.unwrap();
    let link = format!("{}:sub", kept.unwrap().as_str());
    assert!(two.git("there", &["show", &link]).ends_with("outside"));
    assert!(
        two.at("there/sub").is_symlink(),
        "the link of the person stays"
    );
    fs::remove_file(two.at("there/sub")).unwrap();
    assert_eq!(two.state("there"), before);
    assert_eq!(two.read("outside/one.txt"), "not of the project\n");
}

#[tokio::test]
async fn undoing_keeps_the_files_of_a_folder_that_became_a_repo() {
    for (has_commit, is_reset) in [(true, false), (false, false), (true, true), (false, true)] {
        let two = Two::new();
        two.write("here/sub/one.txt", "one\n");
        let photo = two.carry("here", "there").await;
        let there = two.repo("there").await;
        two.put("there", &photo).await.unwrap();
        two.write("there/sub/one.txt", "changed meanwhile\n");
        two.git("there/sub", &["init", "-q"]);
        if has_commit {
            two.save("there/sub", "inner");
        }
        if is_reset {
            two.git("there", &["reset", "-q"]);
        }
        let kept = undo(&there, &agent(), &two.at("crossing")).await;
        if !has_commit && is_reset {
            assert_eq!(kept, Err(CodeWhy::NotUndone), "git does not read it");
            assert_eq!(two.read("there/sub/one.txt"), "changed meanwhile\n");
            continue;
        }
        let kept = kept.unwrap().unwrap();
        let mine = format!("{}:sub/one.txt", kept.as_str());
        assert_eq!(two.git("there", &["show", &mine]), "changed meanwhile");
    }
}

#[tokio::test]
async fn undoing_keeps_a_commit_made_meanwhile_even_with_nothing_else_changed() {
    let two = Two::new();
    two.work();
    let photo = two.carry("here", "there").await;
    let there = two.repo("there").await;
    let before = two.state("there");
    two.put("there", &photo).await.unwrap();
    two.save("there", "made meanwhile");
    let made = two.git("there", &["rev-parse", "HEAD"]);
    let kept = undo(&there, &agent(), &two.at("crossing")).await.unwrap();
    assert_eq!(two.state("there"), before);
    let kept = kept.expect("the commit is in no branch any more");
    let parent = format!("{}^1", kept.as_str());
    assert_eq!(two.git("there", &["rev-parse", &parent]), made);
}

#[tokio::test]
async fn a_change_of_the_same_size_in_the_same_instant_is_seen() {
    let two = Two::new();
    two.write_at_once("here/a.txt", "b\n");
    let photo = two.carry("here", "there").await;
    let shown = format!("{}:a.txt", photo.tree.as_str());
    assert_eq!(two.git("here", &["show", &shown]), "b");

    let there = two.repo("there").await;
    two.put("there", &photo).await.unwrap();
    two.write_at_once("there/a.txt", "c\n");
    let kept = undo(&there, &agent(), &two.at("crossing")).await.unwrap();
    assert_eq!(two.read("there/a.txt"), "a\n");
    let mine = format!("{}:a.txt", kept.unwrap().as_str());
    assert_eq!(two.git("there", &["show", &mine]), "c");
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
    assert_eq!(shown.changes[0].kind, Kind::Edited);
    let lines = |sign| {
        let lines = shown.changes[0].lines.iter();
        lines.filter(|line| line.sign == sign).count()
    };
    assert_eq!(lines(Sign::Goes), 1);
    assert_eq!(lines(Sign::Comes), shown.changes[0].come);
    assert_eq!(shown.changes[1].kind, Kind::Added);
    assert_eq!(shown.changes[1].go, 0);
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
    two.git(
        "there",
        &[
            "remote",
            "set-url",
            "origin",
            "https://me:secret@example.com/a/b.git",
        ],
    );
    let apart = two.apart("apart", Some("there"));
    let before = two.state("there");
    let beside = apart.prepare(&agent(), &photo, Some(&bundle)).await;
    let beside = beside.unwrap();
    assert!(!two.at("apart").exists());
    assert!(!beside.folder().join("a.txt").exists());
    apart.open(&beside, &photo).await.unwrap();
    assert_eq!(two.state("there"), before);
    assert!(two.at("apart/.git").is_dir() && !beside.folder().exists());
    assert_eq!(two.read("apart/a.txt"), "a changed\n");
    assert_eq!(two.git("apart", &["branch", "--show-current"]), "work");
    assert_eq!(two.photo("apart").await.unwrap().tree, photo.tree);
    assert_eq!(two.git("apart", &["for-each-ref", "refs/kiwibridge"]), "");
    let config = two.read("apart/.git/config");
    assert!(!config.contains("secret") && !config.contains("somewhere"));
    assert!(config.contains("https://example.com/a/b.git"));
    let again = apart.prepare(&agent(), &photo, Some(&bundle)).await;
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
    let made = two.apart("made", None);
    let beside = made.prepare(&agent(), &photo, Some(&bundle)).await;
    made.open(&beside.unwrap(), &photo).await.unwrap();
    assert_eq!(two.git("made", &["rev-list", "--count", "HEAD"]), "2");
    assert_eq!(two.read("made/new/c.txt"), "c\n");
}

#[tokio::test]
async fn a_new_folder_only_goes_away_when_it_is_ours_and_untouched() {
    let two = Two::new();
    two.work();
    let here = two.repo("here").await;
    let photo = two.photo("here").await.unwrap();
    let bundle = two.at("bundle");
    let agent = agent();
    pack(&here, &agent, &photo, &[], &bundle).await.unwrap();
    let made = two.apart("made", None);
    let prepare = || made.prepare(&agent, &photo, Some(&bundle));

    let left = prepare().await.unwrap();
    assert_eq!(made.take_back().await, Ok(true));
    assert!(!left.folder().exists() && !two.at("made").exists());

    made.open(&prepare().await.unwrap(), &photo).await.unwrap();
    assert_eq!(made.take_back().await, Ok(true));
    assert!(!two.at("made").exists());

    made.open(&prepare().await.unwrap(), &photo).await.unwrap();
    two.write("made/a.txt", "by the person\n");
    assert_eq!(made.take_back().await, Ok(false));
    assert_eq!(two.read("made/a.txt"), "by the person\n");
    assert_eq!(made.take_back().await, Ok(true));
    assert!(two.at("made").exists());

    fs::remove_dir_all(two.at("made")).unwrap();
    let beside = prepare().await.unwrap();
    two.write("made/theirs.txt", "theirs\n");
    let open = made.open(&beside, &photo).await;
    assert_eq!(open.err(), Some(CodeWhy::FolderTaken));
    assert_eq!(made.take_back().await, Ok(true));
    assert_eq!(two.read("made/theirs.txt"), "theirs\n");
    assert!(!beside.folder().exists());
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
        ".mcp.jſon",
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

#[tokio::test]
async fn a_change_hidden_from_git_is_refused_and_not_touched() {
    for flag in ["--assume-unchanged", "--skip-worktree"] {
        let two = Two::new();
        two.work();
        two.git("there", &["update-index", flag, "a.txt"]);
        two.write("there/a.txt", "mine\n");
        let photo = two.carry("here", "there").await;
        assert_eq!(two.put("there", &photo).await, Err(CodeWhy::HiddenChanges));
        assert_eq!(two.read("there/a.txt"), "mine\n");
    }
}

#[tokio::test]
async fn a_file_added_by_force_goes_and_comes_back() {
    let two = Two::new();
    two.work();
    two.git("here", &["add", "-f", ".env"]);
    let photo = two.carry("here", "there").await;
    two.put("there", &photo).await.unwrap();
    assert_eq!(two.read("there/.env"), "kept here\n");
    let back = two.carry("there", "here").await;
    assert_eq!(back.tree, photo.tree);
    two.put("here", &back).await.unwrap();
    assert_eq!(two.read("here/.env"), "kept here\n");
}

#[tokio::test]
async fn a_script_is_still_a_script_after_a_computer_that_does_not_know_modes() {
    let two = Two::new();
    two.write("here/run.sh", "#!/bin/sh\n");
    two.git("here", &["add", "run.sh"]);
    two.git("here", &["update-index", "--chmod=+x", "run.sh"]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::Permissions::from_mode(0o755);
        fs::set_permissions(two.at("here/run.sh"), mode).unwrap();
    }
    two.git("there", &["config", "core.fileMode", "false"]);
    let photo = two.carry("here", "there").await;
    two.put("there", &photo).await.unwrap();
    let back = two.photo("there").await.unwrap();
    assert_eq!(back.tree, photo.tree);
    let mode = two.git("there", &["ls-tree", back.tree.as_str(), "run.sh"]);
    assert!(mode.starts_with("100755"), "{mode}");
}

#[tokio::test]
async fn an_ignored_file_is_not_lost_to_a_folder_of_the_same_name() {
    let two = Two::new();
    two.write("there/.env", "theirs\n");
    two.write("here/.gitignore", "\n");
    two.write("here/.env/x", "comes\n");
    let photo = two.carry("here", "there").await;
    assert_eq!(two.put("there", &photo).await, Err(CodeWhy::FolderChanged));
    assert_eq!(two.read("there/.env"), "theirs\n");
}

#[tokio::test]
async fn another_branch_on_the_same_commit_is_not_as_it_was_left() {
    let two = Two::new();
    two.work();
    two.carry("here", "there").await;
    let here = two.repo("here").await;
    let stands = standing(&here, &agent(), &two.at("crossing")).await;
    assert!(matches!(stands, Ok(Standing::Ready(_))));
    two.git("here", &["switch", "-q", "-c", "other"]);
    let stands = standing(&here, &agent(), &two.at("crossing")).await;
    assert_eq!(stands, Ok(Standing::Changed(Vec::new())));
}

#[tokio::test]
async fn before_anything_is_sent_the_origin_knows_if_the_other_is_only_behind() {
    let two = Two::new();
    two.work();
    two.git("there", &["branch", "work"]);
    let (here, there) = (two.repo("here").await, two.repo("there").await);
    let photo = two.photo("here").await.unwrap();
    let was = branch_of(&there, "work").await.unwrap();
    follows(&here, was.as_ref(), &photo.base).await.unwrap();
    two.git("there", &["switch", "-q", "work"]);
    two.write("there/mine.txt", "mine\n");
    two.save("there", "mine");
    let was = branch_of(&there, "work").await.unwrap();
    let told = follows(&here, was.as_ref(), &photo.base).await;
    assert_eq!(told, Err(CodeWhy::LosesCommits));
}

#[tokio::test]
async fn a_conflict_left_by_a_stash_is_refused() {
    let two = Two::new();
    two.write("here/a.txt", "one\n");
    two.git("here", &["stash", "push", "-q"]);
    two.write("here/a.txt", "two\n");
    two.save("here", "two");
    let popped = Command::new("git")
        .args(["stash", "pop", "-q"])
        .current_dir(two.at("here"))
        .output();
    assert!(!popped.unwrap().status.success());
    assert_eq!(two.photo("here").await, Err(CodeWhy::Midway));
}

#[tokio::test]
async fn two_folders_that_differ_only_in_case_are_seen() {
    let two = Two::new();
    let blob = two.git("here", &["rev-parse", "HEAD:a.txt"]);
    for path in ["Dir/a", "dir/b"] {
        let entry = format!("100644,{blob},{path}");
        let words = ["-c", "core.ignoreCase=false", "update-index", "--add"];
        two.git(
            "here",
            &[words.as_slice(), &["--cacheinfo", &entry]].concat(),
        );
    }
    let tree = super::repo::Sha::new(&two.git("here", &["write-tree"])).unwrap();
    let here = two.repo("here").await;
    assert!(shape(&here, &tree).await.unwrap().differ_only_in_case);
}

#[tokio::test]
async fn an_object_git_would_not_make_is_refused_on_the_way_in() {
    let two = Two::new();
    let (here, there) = (two.repo("here").await, two.repo("there").await);
    let good = two.photo("here").await.unwrap();
    let blob = two.git("here", &["rev-parse", "HEAD:a.txt"]);
    let known = haves(&there).await.unwrap();
    for name in [
        ".",
        "..",
        ".git",
        ".GIT",
        "git~1",
        "a/b",
        ".claude/settings.json",
    ] {
        let mut raw = format!("100644 {name}\0").into_bytes();
        raw.extend((0..20).map(|at| u8::from_str_radix(&blob[at * 2..at * 2 + 2], 16).unwrap()));
        fs::write(two.at("raw"), raw).unwrap();
        let words = ["hash-object", "-t", "tree", "-w", "--literally", "../raw"];
        let tree = super::repo::Sha::new(&two.git("here", &words)).unwrap();
        let words = ["commit-tree", tree.as_str(), "-p", good.base.as_str()];
        let tip = two.git("here", &[words.as_slice(), &["-m", "bad"]].concat());
        let tip = super::repo::Sha::new(&tip).unwrap();
        let bad = Snapshot {
            tip: tip.clone(),
            tree,
            ..good.clone()
        };
        for haves in [&[][..], &known] {
            let bundle = two.at("bundle");
            assert!(pack(&here, &agent(), &bad, haves, &bundle).await.unwrap());
            let got = fetch(&there, &agent(), &bad, Some(&bundle)).await;
            assert_eq!(got, Err(CodeWhy::Git), "{name}");
            let has = there.git(&["cat-file", "-e", tip.as_str()]).await;
            assert!(!has.succeeded(), "{name}");
        }
    }
    assert_eq!(two.git("there", &["for-each-ref", "refs/kiwibridge"]), "");
    assert_eq!(beside(&two), ["bundle"]);
}

fn beside(two: &Two) -> Vec<String> {
    let names = fs::read_dir(&two.0).unwrap().flatten();
    let names = names.map(|it| it.file_name().to_string_lossy().into_owned());
    names.filter(|it| it.starts_with("bundle")).collect()
}

#[tokio::test]
async fn a_bundle_comes_in_on_what_is_already_there_and_a_torn_one_does_not() {
    let two = Two::new();
    let (here, there) = (two.repo("here").await, two.repo("there").await);
    let long: String = (0..4000).map(|at| format!("line {at}\n")).collect();
    two.write("here/long.txt", &long);
    two.save("here", "long");
    two.git("there", &["fetch", "-q", "origin", "work"]);
    two.git("there", &["update-ref", "refs/heads/old", "FETCH_HEAD"]);
    two.write("here/long.txt", &format!("{long}one more\n"));
    let photo = two.photo("here").await.unwrap();
    let bundle = two.at("bundle");
    let known = haves(&there).await.unwrap();
    assert!(
        pack(&here, &agent(), &photo, &known, &bundle)
            .await
            .unwrap()
    );
    let whole = fs::read(&bundle).unwrap();
    let blank = whole.windows(2).position(|it| it == b"\n\n").unwrap();
    assert!(whole.starts_with(b"# v2 git bundle\n-"));
    let v3 = [b"# v3 git bundle\n", &whole[16..]].concat();
    let torn = [
        &whole[..blank + 1],
        &whole[..whole.len() - 30],
        &whole[16..],
        &[&whole[..blank + 1], &whole[blank + 2..]].concat(),
        &[&whole[..], b"more"].concat(),
        &v3,
        b"",
    ];
    for bytes in torn {
        fs::write(&bundle, bytes).unwrap();
        let got = fetch(&there, &agent(), &photo, Some(&bundle)).await;
        assert_eq!(got, Err(CodeWhy::Git));
    }
    fs::write(&bundle, whole).unwrap();
    fetch(&there, &agent(), &photo, Some(&bundle))
        .await
        .unwrap();
    assert_eq!(beside(&two), ["bundle"]);
}

#[tokio::test]
async fn a_long_file_shows_only_what_changes_and_says_how_much_when_cut() {
    let two = Two::new();
    let long = |rule: &str| {
        let line = |at: usize| match at {
            60 => format!("rule {rule}\n"),
            _ => format!("line {at}\n"),
        };
        (0..120).map(line).collect::<String>()
    };
    let settings = "here/.claude/settings.json";
    two.write("here/.gitattributes", "* -diff\n");
    two.write(settings, &long("old"));
    two.save("here", "settings");
    let first = two.photo("here").await.unwrap();
    two.write(settings, &long("new"));
    let second = two.photo("here").await.unwrap();
    let here = two.repo("here").await;
    let shown = guarded(&here, Some(&first.tree), &second.tree);
    let mut change = shown.await.unwrap().changes.remove(0);
    let said: Vec<_> = change.lines.iter().map(|it| (it.sign, &*it.text)).collect();
    assert_eq!(said.len(), 10);
    assert_eq!(said[0], (Sign::Skips, ""));
    assert_eq!(said[1], (Sign::Stays, "line 57"));
    assert_eq!(said[4], (Sign::Goes, "rule old"));
    assert_eq!(said[5], (Sign::Comes, "rule new"));
    assert_eq!(said[9], (Sign::Skips, ""));
    assert!(!change.is_cut);
    change.cut(10);
    assert_eq!((change.come, change.go, change.is_cut), (1, 1, true));
    assert_eq!(change.lines.last().unwrap().text, "lin");
    change.cut(0);
    assert!(change.lines.iter().all(|line| line.text.is_empty()));
}
