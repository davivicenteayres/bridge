use std::collections::BTreeSet;
use std::io::Write;
use std::pin::pin;
use std::process::{Command, Stdio};
use std::task::Poll;
use std::time::Duration;

use tokio::time::timeout;

use super::conducting::{
    Fault, THERE, Wire, both_control, check, go_with, lands_with, opened_with, pair, powers,
};
use super::moving::{AGENT, There};
use super::receiving::{landing, receiver};
use super::*;
use crate::code::accepted;
use crate::code::guarded::Guarded;
use crate::code::repo::Sha;
use crate::crossing::ledger::{KeptAside, Landing, Phase};
use crate::order::Base64Bytes;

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
        .args(["-c", "commit.gpgsign=false"])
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
    with_code_and_ends(brings, "false")
}

fn with_code_and_ends(brings: bool, autocrlf: &str) -> (There, There) {
    let ends = format!("core.autocrlf={autocrlf}");
    let (here, there) = pair(brings);
    both_control(&here, &there);
    let (from, to) = sides(&here, &there, brings);
    from.agent().runs_git = true;
    to.agent().runs_git = true;
    git(from, &["init", "-q", "-b", "main"]);
    git(from, &["config", "core.autocrlf", autocrlf]);
    write(from, "a.txt", "a\n");
    write(from, "old.txt", "old\n");
    write(from, ".gitignore", ".env\n");
    save(from, "first");
    let source = from.place.project().to_string_lossy().into_owned();
    git(to, &["clone", "-q", "-c", &ends, &source, "."]);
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

fn says_no<'a>(_: Guarded) -> Answers<'a> {
    Box::pin(std::future::ready(false))
}

async fn seen(from: &There) -> Sha {
    from.hands.code_there(AGENT).await.unwrap().seen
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

async fn ends_whole(
    here: &mut There,
    there: &mut There,
    brings: bool,
    said: Option<Moved>,
    case: &str,
) -> Moved {
    *here = std::mem::replace(here, receiver()).reopen();
    *there = std::mem::replace(there, receiver()).reopen();
    both_control(here, there);
    for one in [&*here, &*there] {
        one.process_begun.store(9, Ordering::Relaxed);
    }
    here.hands.turn_on_what_never_left().await;
    there.hands.turn_on_what_never_left().await;
    leaves_no_journal(sides(here, there, brings).1, case);
    let whole = Wire::new(there, None);
    let settled = here.hands.settle(&whole).await;
    let settled = settled.first().map(|(_, end)| *end);
    let never_began = Moved::Stayed(Because::LineLost);
    let moved = settled.or(said).unwrap_or(never_began);
    let (from, to) = sides(here, there, brings);
    if moved == Moved::Arrived(Arrival::Asleep) {
        let awake = |there: &There| there.agent().status.is_some();
        assert!(!awake(from) && !awake(to), "{case}");
    } else {
        check(here, there, moved, brings, case);
    }
    has_all_of_it(from, case);
    if matches!(moved, Moved::Arrived(_)) {
        has_all_of_it(to, case);
    } else {
        is_as_it_was(to, case);
    }
    leaves_no_journal(to, case);
    moved
}

#[tokio::test(start_paused = true)]
async fn one_that_closed_with_the_code_in_place_tidies_it_up_alone_when_it_opens() {
    let steps = {
        let (here, there) = with_code(false);
        let seen = seen(&here).await;
        let wire = Wire::new(&there, None);
        go_with(&here, &wire, false, Some((&seen, true))).await;
        wire.steps()
    };
    for autocrlf in ["false", "true"] {
        let (here, there) = with_code_and_ends(false, autocrlf);
        let sha = seen(&here).await;
        let wire = Wire::new(&there, Some((steps - 1, Fault::AllFrom)));
        go_with(&here, &wire, false, Some((&sha, true))).await;
        let known = there.arrivals.ledger().all().unwrap().remove(0);
        assert_eq!(known.phase, Phase::Receiving);
        let core = &there.hands.0;
        core.unpacked(MAC, &known.id).await.unwrap();
        let ready = core.code_in(&known).await.unwrap().unwrap();
        core.place_code(&known, &ready, None).await.unwrap();
        has_all_of_it(&there, autocrlf);
        let there = there.reopen();
        there.hands.turn_on_what_never_left().await;
        is_as_it_was(&there, autocrlf);
        leaves_no_journal(&there, autocrlf);
    }
}

#[tokio::test(start_paused = true)]
async fn tidying_up_waits_its_turn_and_leaves_the_code_that_arrived_meanwhile() {
    let steps = {
        let (here, there) = with_code(false);
        let seen = seen(&here).await;
        let wire = Wire::new(&there, None);
        go_with(&here, &wire, false, Some((&seen, true))).await;
        wire.steps()
    };
    let (here, there) = with_code(false);
    let sha = seen(&here).await;
    let wire = Wire::new(&there, Some((steps - 1, Fault::AllFrom)));
    go_with(&here, &wire, false, Some((&sha, true))).await;
    let known = there.arrivals.ledger().all().unwrap().remove(0);
    assert_eq!(known.phase, Phase::Receiving);
    let core = &there.hands.0;
    let turn = core.changing.lock().await;
    let mut tidies = pin!(core.finish_code());
    let soon = Duration::from_secs(1);
    assert!(timeout(soon, &mut tidies).await.is_err());
    let landed = core.land(MAC, &known.id, None).await;
    assert!(landed.is_ok(), "{landed:?}");
    has_all_of_it(&there, "landed");
    assert!(timeout(soon, &mut tidies).await.is_err());
    drop(turn);
    tidies.await;
    has_all_of_it(&there, "tidied");
}

async fn until_it_closes<T>(work: impl Future<Output = T>, rests: usize) -> Option<T> {
    let (mut work, mut left) = (pin!(work), rests);
    std::future::poll_fn(|context| {
        if left == 0 {
            return Poll::Ready(None);
        }
        left -= 1;
        work.as_mut().poll(context).map(Some)
    })
    .await
}

#[tokio::test(start_paused = true)]
async fn wherever_both_close_the_folder_is_whole_or_as_it_was() {
    for brings in [false, true] {
        let mut ends = [0, 0];
        for rests in 1.. {
            let case = format!("{brings} closes at {rests}");
            let (mut here, mut there) = with_code(brings);
            let seen = seen(sides(&here, &there, brings).0).await;
            let wire = Wire::new(&there, None);
            let moving = go_with(&here, &wire, brings, Some((&seen, true)));
            if until_it_closes(moving, rests).await.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
            let moved = ends_whole(&mut here, &mut there, brings, None, &case).await;
            ends[usize::from(matches!(moved, Moved::Arrived(_)))] += 1;
        }
        assert!(ends.iter().all(|count| *count > 0), "{brings} {ends:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn one_that_cannot_open_there_leaves_the_folder_as_it_was() {
    for (brings, autocrlf) in [
        (false, "false"),
        (true, "false"),
        (false, "true"),
        (true, "true"),
    ] {
        let (here, there) = with_code_and_ends(brings, autocrlf);
        let (from, to) = sides(&here, &there, brings);
        let seen = seen(from).await;
        {
            let mut there = to.agent();
            (there.is_listed, there.can_remove) = (true, false);
        }
        let wire = Wire::new(&there, None);
        let moved = go_with(&here, &wire, brings, Some((&seen, true))).await;
        assert_eq!(moved, Moved::Stayed(Because::Refused(Why::Failed)));
        is_as_it_was(to, autocrlf);
        leaves_no_journal(to, autocrlf);
    }
}

#[tokio::test(start_paused = true)]
async fn what_the_person_changed_meanwhile_is_told_until_it_is_seen() {
    let (here, there) = with_code(false);
    let seen = seen(&here).await;
    let wire = Wire::new(&there, None);
    go_with(&here, &wire, false, Some((&seen, false))).await;
    let known = there.arrivals.ledger().all().unwrap().remove(0);
    let ledger = there.arrivals.ledger();
    let kept = KeptAside {
        folder: "/work/docs".to_owned(),
        commit: seen,
    };
    ledger.kept_aside(&known.id, Some(kept.clone())).unwrap();
    let there = there.reopen();
    let told = there.hands.kept_aside().unwrap();
    assert_eq!(told.len(), 1);
    let (folder, commit) = (&told[0].folder, told[0].commit.as_ref());
    assert_eq!(&told[0].crossing, &known.id);
    assert_eq!((folder, commit), (&kept.folder, Some(&kept.commit)));
    there.hands.saw_kept_aside(&known.id, true).await.unwrap();
    assert_eq!(there.hands.kept_aside().unwrap().len(), 1);
    there.hands.saw_kept_aside(&known.id, false).await.unwrap();
    assert!(there.hands.kept_aside().unwrap().is_empty());
}

#[tokio::test]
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
                moved = ends_whole(&mut here, &mut there, brings, Some(moved), &case).await;
                assert!(!matches!(moved, Moved::Unsettled(_)), "{case}");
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
async fn what_was_accepted_once_in_a_project_is_not_asked_again() {
    for brings in [false, true] {
        let (here, there) = with_code(brings);
        let (from, _) = sides(&here, &there, brings);
        write(from, HOOKS, "{}\n");
        let sha = seen(from).await;
        let root = git(from, &["rev-list", "--max-parents=0", "HEAD"]);
        let roots = [Sha::new(&root).unwrap()];
        let wire = Wire::new(&there, None);
        go_with(&here, &wire, brings, Some((&sha, true))).await;
        let orders = wire.asked_code.lock().unwrap().remove(0);
        let ledger = here.arrivals.ledger().folder();
        assert!(accepted::is_known(ledger, &roots, orders.sha256));
        assert!(!accepted::is_known(ledger, &[sha], orders.sha256));
        let core = &here.hands.0;
        let again = core
            .person_accepts(orders.clone(), Some(&roots), &says_no)
            .await;
        assert_eq!(again, Ok(true));
        let other = Guarded {
            sha256: Base64Bytes([9; 32]),
            ..orders
        };
        let refused = core.person_accepts(other, Some(&roots), &says_no).await;
        assert_eq!(refused, Ok(false));
        assert!(!accepted::is_known(ledger, &roots, Base64Bytes([9; 32])));
    }
}

#[tokio::test]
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
async fn what_comes_from_one_that_only_receives_opens_in_a_folder_apart() {
    for brings in [false, true] {
        for says in [false, true] {
            let case = format!("{brings} {says}");
            let (here, there) = with_code(brings);
            here.hands.these_control(BTreeSet::new());
            there.hands.these_control(BTreeSet::new());
            let (from, to) = sides(&here, &there, brings);
            write(from, HOOKS, "{}\n");
            let sha = seen(from).await;
            let wire = Wire::new(&there, None);
            let moved = go_with(&here, &wire, brings, Some((&sha, says))).await;
            is_as_it_was(to, &case);
            let known = to.arrivals.ledger().all().unwrap();
            let apart = known
                .iter()
                .map(|known| to.hands.0.folder_for(known).unwrap())
                .find(|folder| Path::new(folder) != to.place.project());
            let parent = to.place.project().parent().unwrap().to_owned();
            assert_eq!(beside(&parent), 0, "{case}");
            if says {
                let apart = PathBuf::from(apart.expect(&case));
                let text = |path: &str| fs::read_to_string(apart.join(path)).unwrap();
                assert_eq!(moved, Moved::Arrived(Arrival::Awake), "{case}");
                assert_eq!(text("a.txt").trim(), "changed", "{case}");
                assert_eq!(text(HOOKS).trim(), "{}", "{case}");
                assert!(!apart.join(".git/kiwibridge-crossing").exists());
            } else {
                let why = Because::Refused(Why::CodeNotAccepted);
                assert_eq!((moved, apart), (Moved::Stayed(why), None), "{case}");
            }
            let ledger = here.arrivals.ledger().folder();
            let is_kept = ledger.join("accepted-orders.json").exists();
            assert_eq!(is_kept, says && !brings, "{case}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn code_that_goes_home_enters_the_project_and_one_that_was_elsewhere_does_not() {
    let (home, elsewhere) = (THERE, MachineId::new([9; 32]));
    let was_there = |side: &There, places: &[MachineId]| {
        for (at, place) in (1..).zip(places) {
            let was = Landing {
                through: Some(*place),
                ..landing()
            };
            let old = super::moving::id(if at == 1 { 'b' } else { 'c' });
            let ledger = side.arrivals.ledger();
            ledger.asking(&old, *place, AGENT, was, at).unwrap();
            side.arrivals.fate(&old, *place, AGENT, at).unwrap();
        }
    };
    let cases: [(&[MachineId], &[MachineId]); 5] = [
        (&[home], &[]),
        (&[elsewhere], &[]),
        (&[elsewhere, home], &[]),
        (&[home, elsewhere], &[]),
        (&[home], &[elsewhere]),
    ];
    for (told_here, told_at_home) in cases {
        let case = format!("{told_here:?} {told_at_home:?}");
        let (here, there) = with_code(false);
        there.hands.is_here(home);
        powers(&there, true, false, true);
        was_there(&here, told_here);
        was_there(&there, told_at_home);
        let shown = here.hands.code_there(AGENT).await.unwrap().through;
        assert!(shown.iter().rev().eq(told_here), "{case}");
        let wire = Wire::new(&there, None);
        let sha = seen(&here).await;
        let moved = go_with(&here, &wire, false, Some((&sha, true))).await;
        assert_eq!(moved, Moved::Arrived(Arrival::Awake), "{case}");
        let mut known = there.arrivals.ledger().all().unwrap();
        known.retain(|one| one.phase == Phase::Arrived);
        assert_eq!(known.len(), 1, "{case}");
        let known = known.remove(0);
        let is_clean = ![told_here, told_at_home].concat().contains(&elsewhere);
        let folder = there.hands.0.folder_for(&known).unwrap();
        let is_the_project = Path::new(&folder) == there.place.project();
        assert_eq!(is_the_project, is_clean, "{case}");
        let text = read(&there, "a.txt").unwrap();
        assert_eq!(text.trim() == "changed", is_clean, "{case}");
        assert_eq!(opened_with(&there), (is_clean, false), "{case}");
        let through = known.landing.unwrap().through;
        assert_eq!(through, (!is_clean).then_some(elsewhere), "{case}");
    }
}

fn beside(parent: &Path) -> usize {
    let all = fs::read_dir(parent).unwrap().flatten();
    all.filter(|one| {
        one.file_name()
            .to_string_lossy()
            .starts_with(".kiwibridge-")
    })
    .count()
}

#[tokio::test]
async fn a_project_that_is_not_there_is_made_there() {
    for brings in [false, true] {
        for can_open in [true, false] {
            let case = format!("{brings} {can_open}");
            let (here, there) = with_code(brings);
            let (from, to) = sides(&here, &there, brings);
            if !can_open {
                let mut to = to.agent();
                (to.is_listed, to.can_remove) = (true, false);
            }
            let sha = seen(from).await;
            let wire = Wire::new(&there, None);
            let landing = Landing {
                project: Some("novo".to_owned()),
                creates: true,
                ..landing()
            };
            let moved = lands_with(&here, &wire, brings, landing, Some((&sha, true))).await;
            is_as_it_was(to, &case);
            let made = to.hands.0.shelf.made_for(Some("novo")).unwrap();
            assert_eq!(beside(made.parent().unwrap()), 0, "{case}");
            let listed = to.hands.0.shelf.projects().contains_key("novo");
            assert_eq!((made.exists(), listed), (can_open, can_open), "{case}");
            if can_open {
                assert_eq!(moved, Moved::Arrived(Arrival::Awake), "{case}");
                let text = fs::read_to_string(made.join("a.txt")).unwrap();
                assert_eq!(text.trim(), "changed", "{case}");
            } else {
                let why = Because::Refused(Why::Failed);
                assert_eq!(moved, Moved::Stayed(why), "{case}");
            }
        }
    }
}

#[tokio::test]
async fn a_new_project_never_takes_a_name_or_a_folder_that_is_there() {
    let (_, there) = with_code(false);
    let shelf = &there.hands.0.shelf;
    let taken = Err(Why::CodeFolderTaken);
    assert_eq!(shelf.new_project(Some("Side-Project")), taken);
    let free = shelf.new_project(Some("novo")).unwrap();
    fs::create_dir(&free).unwrap();
    assert_eq!(shelf.new_project(Some("novo")), taken);
    for name in [
        "..", "../x", "a/b", "a\\b", "C:x", ".git", "-x", "", "nul", "x.",
    ] {
        assert_eq!(shelf.new_project(Some(name)), Err(Why::CodeNames), "{name}");
    }
}

#[tokio::test]
async fn code_is_never_taken_from_under_an_agent_that_woke() {
    for creates in [false, true] {
        let (here, there) = with_code(false);
        let sha = seen(&here).await;
        let steps = {
            let (here, there) = with_code(false);
            let wire = Wire::new(&there, None);
            go_with(&here, &wire, false, Some((&seen(&here).await, true))).await;
            wire.steps()
        };
        let wire = Wire::new(&there, Some((steps - 1, Fault::AllFrom)));
        let landing = Landing {
            project: creates.then(|| "novo".to_owned()).or(landing().project),
            creates,
            ..landing()
        };
        lands_with(&here, &wire, false, landing, Some((&sha, true))).await;
        let known = there.arrivals.ledger().all().unwrap().remove(0);
        assert_eq!(known.phase, Phase::Receiving, "{creates}");
        let state = there.arrivals.ledger().folder_of(&known.id);
        there.agent().blocks = Some(state.join("state.next"));
        let landed = there.hands.0.land(MAC, &known.id, None).await;
        assert!(landed.is_err(), "{creates}");
        assert!(there.agent().status.is_some(), "{creates}");
        let made = there.hands.0.shelf.made_for(Some("novo")).unwrap();
        let folder = if creates { made } else { there.place.project() };
        let text = fs::read_to_string(folder.join("a.txt")).unwrap();
        assert_eq!(text.trim(), "changed", "{creates}");
    }
}

#[tokio::test]
async fn without_its_folder_what_came_apart_never_opens_in_the_project() {
    let (here, there) = with_code(true);
    here.hands.these_control(BTreeSet::new());
    let sha = seen(&there).await;
    let wire = Wire::new(&there, None);
    go_with(&here, &wire, true, Some((&sha, true))).await;
    let known = here.arrivals.ledger().all().unwrap().remove(0);
    let core = &here.hands.0;
    let apart = core.folder_for(&known).unwrap();
    assert_ne!(Path::new(&apart), here.place.project());
    fs::remove_dir_all(&apart).unwrap();
    assert_eq!(core.folder_for(&known), Err(Why::CodeFolderGone));
    here.agent().status = None;
    let before = here.did("--resume");
    assert_eq!(core.turn_on(&known).await, Followed::BackAsleep);
    assert_eq!(here.did("--resume"), before);
}

#[tokio::test]
async fn a_new_project_only_takes_the_address_of_one_that_controls() {
    for controls in [true, false] {
        let (here, there) = with_code(true);
        if !controls {
            here.hands.these_control(BTreeSet::new());
        }
        let address = "https://example.com/a/b.git";
        git(&there, &["remote", "add", "origin", address]);
        let sha = seen(&there).await;
        let wire = Wire::new(&there, None);
        let landing = Landing {
            project: Some("novo".to_owned()),
            creates: true,
            ..landing()
        };
        lands_with(&here, &wire, true, landing, Some((&sha, true))).await;
        let made = here.hands.0.shelf.made_for(Some("novo")).unwrap();
        let config = fs::read_to_string(made.join(".git/config")).unwrap();
        assert_eq!(config.contains(address), controls);
    }
}
