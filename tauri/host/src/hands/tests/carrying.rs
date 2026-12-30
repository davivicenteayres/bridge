use std::collections::BTreeSet;
use std::io::Write;
use std::process::{Command, Stdio};

use super::conducting::{Fault, Wire, both_control, check, go_with, pair};
use super::moving::{AGENT, There};
use super::*;
use crate::code::repo::Sha;

const HOOKS: &str = ".claude/settings.json";

pub(super) fn really(call: &Call) -> CommandResult {
    let mut git = Command::new("git");
    git.args(&call.arguments)
        .envs(call.env.iter().map(|(name, value)| (name, value.reveal())))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(folder) = &call.folder {
        git.current_dir(folder);
    }
    let mut git = git.spawn().unwrap();
    let mut stdin = git.stdin.take().unwrap();
    let text = call.stdin.clone().unwrap_or_default();
    let writes = std::thread::spawn(move || drop(stdin.write_all(&text)));
    let done = git.wait_with_output().unwrap();
    writes.join().unwrap();
    let said = String::from_utf8_lossy(&done.stdout).into_owned();
    if done.status.success() {
        return CommandResult::success(said);
    }
    let why = String::from_utf8_lossy(&done.stderr).into_owned();
    let mut failed = CommandResult::failure(done.status.code().unwrap_or(-1), why);
    failed.stdout = said;
    failed
}

fn git(at: &There, words: &[&str]) -> String {
    let done = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(words)
        .current_dir(at.place.project())
        .output()
        .unwrap();
    let why = String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success(), "{words:?}: {why}");
    String::from_utf8(done.stdout).unwrap().trim().to_owned()
}

fn write(at: &There, path: &str, text: &str) {
    let path = at.place.project().join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(at: &There, path: &str) -> Option<String> {
    let text = fs::read_to_string(at.place.project().join(path)).ok()?;
    Some(text.replace("\r\n", "\n"))
}

fn save(at: &There, message: &str) {
    git(at, &["add", "-A"]);
    git(at, &["commit", "-qm", message]);
}

fn with_code(brings: bool) -> (There, There) {
    let (here, there) = pair(brings);
    both_control(&here, &there);
    let (from, to) = sides(&here, &there, brings);
    from.agent().runs_git = true;
    to.agent().runs_git = true;
    git(from, &["init", "-q", "-b", "main"]);
    write(from, "a.txt", "a\n");
    write(from, "old.txt", "old\n");
    write(from, ".gitignore", ".env\n");
    save(from, "first");
    let source = from.place.project().to_string_lossy().into_owned();
    git(to, &["clone", "-q", &source, "."]);
    git(from, &["switch", "-q", "-c", "work"]);
    write(from, "b.txt", "committed\n");
    save(from, "second");
    write(from, "a.txt", "changed\n");
    write(from, "new.txt", "new\n");
    write(from, ".env", "secret\n");
    fs::remove_file(from.place.project().join("old.txt")).unwrap();
    (here, there)
}

const fn sides<'a>(here: &'a There, there: &'a There, brings: bool) -> (&'a There, &'a There) {
    if brings { (there, here) } else { (here, there) }
}

async fn seen(from: &There) -> Sha {
    let asked = Following::Code {
        agent: AGENT.to_owned(),
    };
    match from.follow(MAC, &asked).await {
        Outcome::Code(there) => there.seen,
        other => panic!("{other:?}"),
    }
}

fn has_all_of_it(at: &There, case: &str) {
    assert_eq!(git(at, &["branch", "--show-current"]), "work", "{case}");
    assert_eq!(read(at, "a.txt").unwrap(), "changed\n", "{case}");
    assert_eq!(read(at, "b.txt").unwrap(), "committed\n", "{case}");
    assert_eq!(read(at, "new.txt").unwrap(), "new\n", "{case}");
    assert_eq!(read(at, "old.txt"), None, "{case}");
}

fn is_as_it_was(at: &There, case: &str) {
    assert_eq!(git(at, &["branch", "--show-current"]), "main", "{case}");
    assert_eq!(git(at, &["status", "--porcelain"]), "", "{case}");
    assert_eq!(read(at, "a.txt").unwrap(), "a\n", "{case}");
    assert_eq!(read(at, "b.txt"), None, "{case}");
}

fn leaves_no_journal(at: &There, case: &str) {
    for known in at.arrivals.ledger().all().unwrap() {
        let folder = at.arrivals.ledger().folder_of(&known.id);
        let left = crate::code::placing::folder_in(&folder);
        assert_eq!(left, Ok(None), "{case}");
    }
}

#[tokio::test(start_paused = true)]
async fn the_agent_opens_there_with_its_branch_and_what_was_not_committed() {
    for brings in [false, true] {
        let (here, there) = with_code(brings);
        let (from, to) = sides(&here, &there, brings);
        let seen = seen(from).await;
        let wire = Wire::new(&there, None);
        let moved = go_with(&here, &wire, brings, Some((&seen, false))).await;
        let asked = wire.asked_code.lock().unwrap().clone();
        assert_eq!(moved, Moved::Arrived(Arrival::Awake), "{brings}");
        assert!(asked.is_empty(), "nothing there gives orders to Claude");
        has_all_of_it(to, "there");
        has_all_of_it(from, "it stays where it was");
        assert_eq!(read(to, ".env"), None, "what git ignores stays");
        leaves_no_journal(to, "whole");
    }
}

#[tokio::test(start_paused = true)]
async fn whatever_is_lost_the_folder_is_whole_or_as_it_was() {
    for brings in [false, true] {
        let steps = {
            let (here, there) = with_code(brings);
            let seen = seen(sides(&here, &there, brings).0).await;
            let wire = Wire::new(&there, None);
            go_with(&here, &wire, brings, Some((&seen, true))).await;
            wire.steps()
        };
        for step in 0..steps {
            for fault in [Fault::Request, Fault::Answer, Fault::AnswerAndAllAfter] {
                let case = format!("{brings} {step} {fault:?}");
                let (mut here, mut there) = with_code(brings);
                let seen = seen(sides(&here, &there, brings).0).await;
                let wire = Wire::new(&there, Some((step, fault)));
                let mut moved = go_with(&here, &wire, brings, Some((&seen, true))).await;
                (here, there) = (here.reopen(), there.reopen());
                both_control(&here, &there);
                here.hands.turn_on_what_never_left().await;
                there.hands.turn_on_what_never_left().await;
                let whole = Wire::new(&there, None);
                if let Some((_, end)) = here.hands.settle(&whole).await.first() {
                    moved = *end;
                }
                check(&here, &there, moved, brings, &case);
                let (from, to) = sides(&here, &there, brings);
                has_all_of_it(from, &case);
                if matches!(moved, Moved::Arrived(_)) {
                    has_all_of_it(to, &case);
                } else {
                    is_as_it_was(to, &case);
                }
                leaves_no_journal(to, &case);
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn what_gives_orders_to_claude_only_goes_in_with_a_yes() {
    for brings in [false, true] {
        for says in [false, true] {
            let case = format!("{brings} {says}");
            let (here, there) = with_code(brings);
            let (from, to) = sides(&here, &there, brings);
            write(from, HOOKS, "{}\n");
            let seen = seen(from).await;
            let wire = Wire::new(&there, None);
            let moved = go_with(&here, &wire, brings, Some((&seen, says))).await;
            let asked = wire.asked_code.lock().unwrap().clone();
            assert_eq!(asked.len(), 1, "{case}");
            assert!(asked[0].changes.iter().any(|it| it.path == HOOKS), "{case}");
            check(&here, &there, moved, brings, &case);
            if says {
                assert_eq!(moved, Moved::Arrived(Arrival::Awake), "{case}");
                assert_eq!(read(to, HOOKS).unwrap(), "{}\n", "{case}");
            } else {
                let why = Because::Refused(Why::CodeNotAccepted);
                assert_eq!(moved, Moved::Stayed(why), "{case}");
                is_as_it_was(to, &case);
            }
            leaves_no_journal(to, &case);
        }
    }
}

type Before = fn(&There, &There);

#[tokio::test(start_paused = true)]
async fn what_does_not_fit_is_told_before_the_agent_stops() {
    let cases: [(&str, Before, Why); 4] = [
        (
            "a new file the person did not see",
            |from, _| write(from, "late.txt", "late\n"),
            Why::CodeNewFiles,
        ),
        (
            "work of someone there",
            |_, to| write(to, "a.txt", "theirs\n"),
            Why::CodeFolderChanged,
        ),
        (
            "another agent there",
            |_, to| {
                let mut there = to.agent();
                (there.copy_runs, there.copy_name) = (true, "docs-2");
            },
            Why::CodeSomeoneThere,
        ),
        (
            "commits only there",
            |_, to| {
                git(to, &["switch", "-q", "-c", "work"]);
                write(to, "theirs.txt", "theirs\n");
                save(to, "theirs");
                git(to, &["switch", "-q", "main"]);
            },
            Why::CodeLosesCommits,
        ),
    ];
    for brings in [false, true] {
        for (name, before, why) in cases {
            let case = format!("{brings} {name}");
            let (here, there) = with_code(brings);
            let (from, to) = sides(&here, &there, brings);
            let seen = seen(from).await;
            before(from, to);
            let wire = Wire::new(&there, None);
            let moved = go_with(&here, &wire, brings, Some((&seen, true))).await;
            assert_eq!(moved, Moved::Stayed(Because::Refused(why)), "{case}");
            assert_eq!(from.did("stop"), 0, "{case}");
            assert_eq!(read(to, "b.txt"), None, "{case}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn what_comes_from_one_that_only_receives_waits_for_a_folder_apart() {
    for brings in [false, true] {
        let (here, there) = with_code(brings);
        here.hands.these_control(BTreeSet::new());
        there.hands.these_control(BTreeSet::new());
        let (from, to) = sides(&here, &there, brings);
        let seen = seen(from).await;
        let wire = Wire::new(&there, None);
        let moved = go_with(&here, &wire, brings, Some((&seen, true))).await;
        let why = Because::Refused(Why::CodeNotYet);
        assert_eq!(moved, Moved::Stayed(why), "{brings}");
        assert_eq!(from.did("stop"), 0, "{brings}");
        is_as_it_was(to, "apart");
    }
}
