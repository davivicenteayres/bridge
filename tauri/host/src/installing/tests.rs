use std::cell::RefCell;
use std::fs;

use super::*;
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
    for (is_free, anyway, types, leaves, says) in [
        (true, false, None, true, 0),
        (false, false, Some("s"), true, 2),
        (false, false, Some("n"), false, 2),
        (false, false, None, false, 3),
        (false, true, None, true, 1),
    ] {
        let paper = Paper::that_types(types.as_slice());
        assert_eq!(may_leave(is_free, anyway, &paper).await, leaves);
        let said = paper.said.borrow();
        assert_eq!(said.len(), says, "{said:?}");
        let tells_how = said.last().is_some_and(|it| it.contains("--anyway"));
        assert_eq!(tells_how, says == 3);
    }
}
