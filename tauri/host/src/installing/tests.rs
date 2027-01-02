use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;

use super::*;
use crate::crossing::ledger::{Code, CrossingId, Stood, Stopped};
use crate::peers::MachineId;
use crate::roster::tests::Folder;
use crate::terminal::tests::Paper;

#[derive(Default)]
struct Fake {
    ran: RefCell<Vec<String>>,
    version: &'static str,
}

impl System for Fake {
    fn run(&self, program: &str, words: &[&str]) -> Option<String> {
        let line = format!("{program} {}", words.join(" "));
        self.ran.borrow_mut().push(line);
        let said = match words {
            ["version"] => self.version,
            [.., "--property=ActiveState", _] => "failed",
            [.., "--property=MainPID", _] => "0",
            _ => "",
        };
        Some(said.to_owned())
    }
}

fn places() -> (Folder, Places) {
    let folder = Folder::new();
    let at = |name: &str| folder.0.join(name);
    let places = Places::of(&at("home"), &at("units"), &at("ours"));
    fs::create_dir_all(&places.programs).unwrap();
    fs::create_dir_all(&places.ours).unwrap();
    (folder, places)
}

fn installer<'a>(system: &'a Fake, places: &'a Places) -> Installer<'a, Fake> {
    Installer {
        system,
        places,
        door: None,
        version: "0.366.10",
        patience: Duration::from_secs(60),
        sets_aside: false,
    }
}

#[test]
fn it_goes_by_name_only_with_its_own_folder_in_the_path() {
    let program = Path::new("/home/some one/.local/bin/bridge-host");
    for (paths, goes) in [
        (Some("/usr/bin:/home/some one/.local/bin"), true),
        (Some("/home/some one/.local/bin/:/bin"), true),
        (Some("/usr/bin:/home/some one/.local"), false),
        (Some(""), false),
        (None, false),
    ] {
        assert_eq!(
            goes_by_name(program, paths.map(OsStr::new)),
            goes,
            "{paths:?}"
        );
    }
}

#[test]
fn only_a_lower_number_is_older() {
    for (new, here, is) in [
        ("0.366.10", "0.366.9", false),
        ("0.366.10", "0.366.10", false),
        ("0.366.9", "0.366.10", true),
        ("0.365.1400", "0.366.1", true),
        ("0.366.9", "something else", false),
        ("0.366.9", "", false),
    ] {
        assert_eq!(is_older(new, here), is, "{new} {here}");
    }
}

#[test]
fn an_older_one_is_refused_before_anything_is_read() {
    let (_folder, places) = places();
    fs::write(places.program(), "here").unwrap();
    let system = Fake {
        version: "0.367.1",
        ..Fake::default()
    };
    let told = installer(&system, &places).looks_at(Path::new("new"));
    assert_eq!(told, Err(Refused::Older));
}

#[test]
fn with_nobody_open_the_disk_says_if_one_is_moving() {
    let (_folder, places) = places();
    let system = Fake::default();
    let installer = installer(&system, &places);
    assert_eq!(installer.closes_the_door(), Ok(()));
    let one = places.ours.join("crossings").join("ab".repeat(16));
    fs::create_dir_all(&one).unwrap();
    assert_eq!(installer.closes_the_door(), Ok(()));
    fs::write(one.join("state.json"), "torn").unwrap();
    assert_eq!(installer.closes_the_door(), Err(Refused::Crossing));
}

#[test]
fn it_starts_clean_of_earlier_failures_and_gives_up_on_one_that_failed() {
    let (_folder, places) = places();
    let system = Fake::default();
    let installer = installer(&system, &places);
    assert!(installer.starts());
    let ran = system.ran.borrow().join("\n");
    assert!(ran.find("reset-failed").unwrap() < ran.find("restart").unwrap());
    assert!(ran.find("daemon-reload").unwrap() < ran.find("restart").unwrap());
    let began = Instant::now();
    assert!(!installer.answers("sum"));
    assert!(began.elapsed() < Duration::from_secs(10));
}

#[tokio::test]
async fn nobody_is_kept_from_leaving_but_they_are_asked_when_it_is_not_sure() {
    let one = || Moves::These(vec!["O agente docs está mudando para: Mac.".to_owned()]);
    for (moves, anyway, types, leaves, says) in [
        (Moves::None, false, None, true, 0),
        (Moves::NotSure, false, Some("s"), true, 2),
        (Moves::NotSure, false, Some("n"), false, 2),
        (Moves::NotSure, false, None, false, 3),
        (Moves::NotSure, true, None, true, 1),
        (one(), false, Some("s"), true, 3),
        (one(), true, None, true, 2),
    ] {
        let paper = Paper::that_types(types.as_slice());
        assert_eq!(may_leave(&moves, anyway, &paper).await, leaves);
        let said = paper.said.borrow();
        assert_eq!(said.len(), says, "{said:?}");
        let tells_how = said.last().is_some_and(|it| it.contains("--anyway"));
        assert_eq!(tells_how, !leaves && types.is_none());
    }
}

#[test]
fn a_move_it_knows_is_told_by_its_names_and_one_it_cannot_read_is_not() {
    let (_folder, places) = places();
    let system = Fake::default();
    let installer = installer(&system, &places);
    let ledger = Ledger::at(&places.ours.join("crossings"), 100).unwrap();
    let stopped = Stopped {
        process: None,
        code: Code::NotChecked,
        stood: Some(Stood {
            folder: "/home/a".to_owned(),
            name: Some("docs".to_owned()),
            options: None,
        }),
    };
    let id = CrossingId::new(&"a".repeat(32)).unwrap();
    let mac = MachineId::new([7; 32]);
    ledger
        .paused(
            &id,
            mac,
            "4c86d518-b982-4015-a022-6f47f914e501",
            stopped,
            100,
        )
        .unwrap();
    assert_eq!(
        installer.what_moves(),
        Moves::These(vec![
            "O agente docs está mudando para: outro computador.".to_owned()
        ])
    );
    let known = Ledger::unfinished_at(&places.ours.join("crossings")).unwrap();
    let names = BTreeMap::from([(mac, "Mac da Ana".to_owned())]);
    let line = told(&known[0], &names);
    assert_eq!(line, "O agente docs está mudando para: Mac da Ana.");
    fs::write(ledger.folder().join(id.as_str()).join("state.json"), "{").unwrap();
    assert_eq!(installer.what_moves(), Moves::NotSure);
}

#[test]
fn a_torn_record_is_told_as_such_and_only_set_aside_with_a_yes() {
    let (_folder, places) = places();
    let system = Fake::default();
    let crossings = places.ours.join("crossings");
    drop(Ledger::at(&crossings, 100).unwrap());
    let one = crossings.join("a".repeat(32));
    fs::create_dir(&one).unwrap();
    fs::write(one.join("state.json"), "{").unwrap();
    let refuses = installer(&system, &places);
    assert_eq!(refuses.is_still_free(), Err(Refused::Crossing));
    assert!(one.exists());
    let goes = Installer {
        sets_aside: true,
        ..installer(&system, &places)
    };
    assert_eq!(goes.closes_the_door(), Ok(()));
    assert!(one.exists(), "nothing moves while the old is open");
    assert_eq!(goes.is_still_free(), Ok(()));
    assert!(!one.exists());
    let aside = crossings.join(format!("unreadable-{}", "a".repeat(32)));
    assert_eq!(fs::read_to_string(aside.join("state.json")).unwrap(), "{");
    assert_eq!(refuses.closes_the_door(), Ok(()));
}

#[test]
fn a_service_that_does_not_answer_is_not_taken_for_a_moving_agent() {
    let (folder, places) = places();
    let door = folder.0.join("door");
    let listens = std::os::unix::net::UnixListener::bind(&door).unwrap();
    std::thread::spawn(move || {
        for line in listens.incoming().flatten() {
            let mut line = line;
            let _ = std::io::Write::write_all(&mut line, b"{\"open\":{\"version\":999}}\n");
        }
    });
    let system = Fake::default();
    let installer = Installer {
        door: Some(door),
        ..installer(&system, &places)
    };
    assert_eq!(installer.closes_the_door(), Ok(()));
    assert_eq!(installer.what_moves(), Moves::None);
}

#[test]
fn only_what_the_question_did_not_show_is_asked_again() {
    let these = |all: &[&str]| Moves::These(all.iter().map(|it| (*it).to_owned()).collect());
    for (now, shown, were) in [
        (Moves::None, Moves::None, true),
        (Moves::None, these(&["a"]), true),
        (Moves::NotSure, Moves::NotSure, true),
        (Moves::NotSure, these(&["a"]), false),
        (these(&["a"]), Moves::NotSure, false),
        (these(&["a"]), Moves::None, false),
        (these(&["a"]), these(&["a", "b"]), true),
        (these(&["a", "b"]), these(&["a"]), false),
    ] {
        assert_eq!(now.were_all_in(&shown), were, "{now:?} {shown:?}");
    }
}
