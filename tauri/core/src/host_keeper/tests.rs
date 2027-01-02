use std::sync::atomic::{AtomicU32, Ordering};

use super::*;

const READY: &str = r#"echo '{"ready":{"version":1}}'"#;
static NEXT: AtomicU32 = AtomicU32::new(0);

fn accounts() -> Option<Accounts> {
    Accounts::new("https://ours.example")
}

struct Kept {
    keeper: HostKeeper,
    told: mpsc::Receiver<Told>,
    folder: PathBuf,
}

impl Drop for Kept {
    fn drop(&mut self) {
        self.keeper.stop();
        drop(std::fs::remove_dir_all(&self.folder));
    }
}

impl Kept {
    fn with(script: &str, has_list: bool) -> Self {
        Self::running("/bin/sh", script, has_list)
    }

    fn running(program: &'static str, script: &str, has_list: bool) -> Self {
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder =
            std::env::temp_dir().join(format!("kb-keeper-{}-{number}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        if has_list {
            std::fs::write(folder.join(LIST), "{}").unwrap();
        }
        let pace = Pace {
            first: Duration::from_millis(50),
            longest: Duration::from_millis(100),
            resting: Duration::from_millis(50),
            ..Pace::default()
        };
        let deaf: Hears = Arc::new(|_| {});
        let script = format!(
            "KEPT='{0}'; echo \"x$1\" >> \"$KEPT/opened\"; {script}",
            folder.display()
        );
        let open: Open = Box::new(move |how| {
            let mut arguments = vec!["-c", &script, "host"];
            arguments.extend(how.arguments());
            opened(Path::new(program), &arguments, &deaf)
        });
        let (says, told) = mpsc::channel();
        let keeper = HostKeeper::new(folder.clone(), pace, open, accounts(), move |what| {
            drop(says.send(what));
        });
        Self {
            keeper,
            told,
            folder,
        }
    }

    fn next(&self) -> Told {
        self.told.recv_timeout(Duration::from_secs(10)).unwrap()
    }

    fn openings(&self) -> Vec<String> {
        let all = std::fs::read_to_string(self.folder.join("opened")).unwrap_or_default();
        all.lines().map(str::to_owned).collect()
    }

    fn times_opened(&self) -> usize {
        self.openings().len()
    }
}

fn closed(how: Closing, left: &[u64]) -> Told {
    Told::Closed {
        how,
        left: left.iter().copied().collect(),
    }
}

#[test]
fn a_request_goes_out_and_its_news_come_back() {
    let script = format!(
        r#"{READY}; read line; case "$line" in *'"wants"'*'"errand":1'*) ;; *) exit 3;; esac
        echo '{{"asks":{{"number":4,"what":"orderKey"}}}}'; read line
        case "$line" in *'"failed"'*'"number":4'*) ;; *) exit 3;; esac
        echo '{{"crosses":{{"errand":1,"crossing":"x"}}}}'
        echo '{{"confirming":{{"errand":1,"isOpen":true}}}}'
        echo '{{"news":{{"errand":1,"what":{{"ended":"noRoad"}}}}}}'
        echo '{{"settled":{{"crossing":"x","how":{{"arrived":"awake"}}}}}}'; cat"#
    );
    let kept = Kept::with(&script, true);
    let errand = kept.keeper.number();
    assert_eq!(kept.keeper.ask(errand, &json!("crossings")), Ok(()));
    let crossing = "x".to_owned();
    let expected = [
        Told::Ready,
        Told::Crosses {
            errand,
            crossing: crossing.clone(),
        },
        Told::Confirming {
            errand,
            is_open: true,
        },
        Told::News {
            errand,
            what: json!({"ended": "noRoad"}),
        },
        Told::Settled {
            crossing,
            how: json!({"arrived": "awake"}),
        },
    ];
    for told in expected {
        assert_eq!(kept.next(), told);
    }
}

#[test]
fn the_number_typed_reaches_only_the_join_that_is_going() {
    let script = format!(
        r#"{READY}; read asked; read typed
        case "$typed" in *'"typed"'*'"errand":1'*'"number":"042917"'*) ;; *) exit 3;; esac
        echo '{{"news":{{"errand":1,"what":"waitsForTheirYes"}}}}'; cat"#
    );
    let kept = Kept::with(&script, true);
    let errand = kept.keeper.number();
    assert_eq!(kept.keeper.typed(errand, "042917"), Err(Unasked::NotOpen));
    assert_eq!(kept.keeper.ask(errand, &json!("join")), Ok(()));
    for wrong in ["", "42917", "04291７", "042 917", "0429171"] {
        assert_eq!(kept.keeper.typed(errand, wrong), Err(Unasked::NotOpen));
    }
    assert_eq!(
        kept.keeper.typed(errand + 1, "042917"),
        Err(Unasked::NotOpen)
    );
    assert_eq!(kept.keeper.typed(errand, "042917"), Ok(()));
    assert_eq!(kept.next(), Told::Ready);
    let what = json!("waitsForTheirYes");
    assert_eq!(kept.next(), Told::News { errand, what });
}

#[test]
fn the_yes_to_a_big_talk_reaches_only_the_errand_that_is_going() {
    let script = format!(
        r#"{READY}; read asked; read said
        case "$said" in *'"goesOn":{{"errand":1}}'*) ;; *) exit 3;; esac
        echo '{{"news":{{"errand":1,"what":"waitsForTheirYes"}}}}'; cat"#
    );
    let kept = Kept::with(&script, true);
    let errand = kept.keeper.number();
    assert_eq!(kept.keeper.ask(errand, &json!("crossings")), Ok(()));
    kept.keeper.goes_on(errand + 1);
    kept.keeper.goes_on(errand);
    assert_eq!(kept.next(), Told::Ready);
    let what = json!("waitsForTheirYes");
    assert_eq!(kept.next(), Told::News { errand, what });
}

#[test]
fn the_photo_of_the_account_goes_to_the_screen_and_its_dots_come_back() {
    let photo = r#"{"number":3,"kind":"jpeg","bytes":"/9j/"}"#;
    let script = format!(
        r#"{READY}; echo '{{"accountPhoto":{photo}}}'; read opened; read broken
        case "$opened" in *'"openedPhoto"'*'"number":3'*'"pixels":"AAAA'*) ;; *) exit 3;; esac
        case "$broken" in *'"number":4,"pixels":null'*) ;; *) exit 3;; esac
        echo '{{"computers":[]}}'; cat"#
    );
    let kept = Kept::with(&script, true);
    let pixels = "A".repeat(PHOTO_LETTERS);
    assert_eq!(
        kept.keeper.opened_photo(3, Some(&pixels)),
        Err(Unasked::NotOpen)
    );
    kept.keeper.wake();
    assert_eq!(kept.next(), Told::Ready);
    let seen: Value = serde_json::from_str(photo).unwrap();
    assert_eq!(kept.next(), Told::AccountPhoto(seen));
    assert_eq!(
        kept.keeper.opened_photo(3, Some("AAAA")),
        Err(Unasked::TooLong)
    );
    assert_eq!(kept.keeper.opened_photo(3, Some(&pixels)), Ok(()));
    assert_eq!(kept.keeper.opened_photo(4, None), Ok(()));
    assert_eq!(kept.next(), Told::Computers(vec![]));
}

#[test]
fn a_use_goes_to_the_screen_and_the_host_hears_it_was_told() {
    let used = r#"{"machine":"02","name":null,"times":[],"cut":null,"lost":null,"unread":null,"owesNotice":true}"#;
    let script = format!(
        r#"{READY}; echo '{{"used":{used}}}'; read told
        [ "$told" = '{{"toldOfUse":"02"}}' ] || exit 3
        echo '{{"computers":[]}}'; cat"#
    );
    let kept = Kept::with(&script, true);
    kept.keeper.wake();
    assert_eq!(kept.next(), Told::Ready);
    let seen: Value = serde_json::from_str(used).unwrap();
    assert_eq!(kept.next(), Told::Used(seen));
    kept.keeper.told_of_use("02");
    assert_eq!(kept.next(), Told::Computers(vec![]));
}

#[test]
fn nothing_opens_without_a_list_until_there_is_one() {
    let kept = Kept::with(&format!("{READY}; cat"), false);
    kept.keeper.wake();
    let asked = Instant::now();
    assert_eq!(
        kept.keeper.ask(1, &json!("crossings")),
        Err(Unasked::NothingKept)
    );
    assert!(asked.elapsed() < Duration::from_secs(5));
    assert_eq!(kept.times_opened(), 0);
    std::fs::write(kept.folder.join(LIST), "{}").unwrap();
    kept.keeper.wake();
    assert_eq!(kept.next(), Told::Ready);
    kept.keeper.wake();
    assert_eq!(kept.keeper.ask(1, &json!("crossings")), Ok(()));
    assert_eq!(kept.times_opened(), 1);
}

#[test]
fn someone_in_an_account_without_a_computer_opens_it_too() {
    let kept = Kept::with(&format!("{READY}; cat"), false);
    std::fs::write(kept.folder.join(ABOUT_YOU), "{}").unwrap();
    kept.keeper.wake();
    assert_eq!(kept.next(), Told::Ready);
    assert_eq!(kept.keeper.ask(1, &json!("account")), Ok(()));
    assert_eq!(kept.times_opened(), 1);
    let arguments = std::fs::read_to_string(kept.folder.join("opened")).unwrap();
    assert_eq!(arguments, "x\n");
}

#[test]
fn with_nothing_to_do_it_rests_until_the_list_changes() {
    let kept = Kept::with("exit 0", true);
    kept.keeper.wake();
    assert_eq!(kept.next(), closed(Closing::NothingToDo, &[]));
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(kept.times_opened(), 1);
    std::fs::write(kept.folder.join(LIST), "{\"more\":1}").unwrap();
    assert_eq!(kept.next(), closed(Closing::NothingToDo, &[]));
    let asked = Instant::now();
    assert_eq!(
        kept.keeper.ask(1, &json!("crossings")),
        Err(Unasked::NotOpen)
    );
    assert!(asked.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_host_that_dies_says_what_was_left_and_opens_again() {
    let kept = Kept::with(&format!("{READY}; read line; exit 1"), true);
    assert_eq!(kept.keeper.ask(7, &json!("crossings")), Ok(()));
    assert_eq!(kept.next(), Told::Ready);
    assert_eq!(kept.next(), closed(Closing::HostGone, &[7]));
    assert_eq!(kept.next(), Told::Ready);
}

#[test]
fn what_is_not_understood_closes_the_talk() {
    let lines = [
        r#"{"news":{"errand":1,"what":{"ended":"noRoad"}}}"#,
        r#"{"ready":{"version":2}}"#,
        "not json",
    ];
    for line in lines {
        let kept = Kept::with(&format!("echo '{line}'; cat"), true);
        kept.keeper.wake();
        assert_eq!(kept.next(), closed(Closing::NotUnderstood, &[]), "{line}");
    }
}

#[test]
fn a_request_is_refused_when_too_long_or_repeated() {
    let kept = Kept::with(&format!("{READY}; cat >/dev/null"), true);
    let long = json!("a".repeat(LONGEST_REQUEST));
    assert_eq!(kept.keeper.ask(1, &long), Err(Unasked::TooLong));
    let photo = |letters| json!({"choosePhoto": {"pixels": "A".repeat(letters)}});
    for letters in [0, PHOTO_LETTERS - 1, PHOTO_LETTERS + 1] {
        let asked = kept.keeper.ask(2, &photo(letters));
        assert_eq!(asked, Err(Unasked::TooLong));
    }
    let mut more = photo(PHOTO_LETTERS);
    more["choosePhoto"]["path"] = json!("there");
    assert_eq!(kept.keeper.ask(2, &more), Err(Unasked::TooLong));
    assert_eq!(kept.keeper.ask(2, &photo(PHOTO_LETTERS)), Ok(()));
    assert_eq!(kept.keeper.ask(1, &json!("crossings")), Ok(()));
    assert_eq!(
        kept.keeper.ask(1, &json!("crossings")),
        Err(Unasked::AlreadyAsked)
    );
}

#[test]
fn stopping_closes_the_host_for_good() {
    let kept = Kept::with(&format!("{READY}; cat >/dev/null"), true);
    kept.keeper.wake();
    assert_eq!(kept.next(), Told::Ready);
    let started = Instant::now();
    kept.keeper.stop();
    assert!(started.elapsed() < GOODBYE);
    kept.keeper.wake();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(kept.times_opened(), 1);
}

#[test]
fn a_host_stopped_for_something_that_was_refused_opens_again() {
    let kept = Kept::with(&format!("{READY}; cat >/dev/null"), true);
    kept.keeper.wake();
    assert_eq!(kept.next(), Told::Ready);
    kept.keeper.stop();
    kept.keeper.resume();
    while kept.next() != Told::Ready {}
    assert_eq!(kept.times_opened(), 2);
}

#[test]
fn a_host_that_ignores_the_goodbye_is_killed() {
    let kept = Kept::with(
        &format!("echo $$ > \"$KEPT/pid\"; {READY}; exec sleep 60"),
        true,
    );
    kept.keeper.wake();
    assert_eq!(kept.next(), Told::Ready);
    let started = Instant::now();
    kept.keeper.stop();
    assert!(started.elapsed() < GOODBYE + Duration::from_secs(2));
    assert_eq!(kept.next(), closed(Closing::HostGone, &[]));
    let pid = std::fs::read_to_string(kept.folder.join("pid")).unwrap();
    let alive = std::process::Command::new("/bin/kill")
        .args(["-0", pid.trim()])
        .output();
    assert!(!alive.unwrap().status.success());
}

#[test]
fn only_our_own_page_opens_and_only_once_for_whoever_asked() {
    let good = format!("https://ours.example/go/{}", "ab".repeat(32));
    let page = |url: &str| {
        format!(r#"echo '{{"news":{{"errand":1,"what":{{"openPage":{{"url":"{url}"}}}}}}}}'"#)
    };
    let gives_up = r#"read line; case "$line" in *givesUp*) ;; *) exit 3;; esac"#;
    let refused = Told::PageRefused { errand: 1 };
    let opens = Told::Opens {
        errand: 1,
        url: good.clone(),
    };
    let login = json!({"login": {"with": "github"}});
    let bad = "https://ours.example.bad/go/ab";
    for (asked, pages, expected) in [
        (&login, vec![good.as_str(), &good], vec![&opens, &refused]),
        (&login, vec![bad], vec![&refused]),
        (&json!("account"), vec![good.as_str()], vec![&refused]),
    ] {
        let pages: Vec<String> = pages.into_iter().map(page).collect();
        let script = format!(
            "{READY}; read line; {}; {gives_up}; exec sleep 60",
            pages.join("; ")
        );
        let kept = Kept::with(&script, true);
        kept.keeper.wake();
        assert_eq!(kept.next(), Told::Ready);
        kept.keeper.ask(1, asked).unwrap();
        for told in expected {
            assert_eq!(&kept.next(), told);
        }
        assert!(kept.told.recv_timeout(Duration::from_millis(200)).is_err());
    }
}

#[test]
fn every_line_the_host_may_say_is_read() {
    let cases = include_str!("../../../../Tests/shared/host-link.json");
    let cases: Value = serde_json::from_str(cases).unwrap();
    for part in ["news", "others", "windows"] {
        for line in cases[part].as_array().unwrap() {
            assert!(
                serde_json::from_value::<Line>(line.clone()).is_ok(),
                "{line}"
            );
        }
    }
    for case in cases["asks"].as_array().unwrap() {
        assert!(serde_json::from_value::<Line>(case["line"].clone()).is_ok());
    }
}

const ONLY_TO_JOIN: &str = r#"[ "$1" = --join ] || exit 0"#;

#[test]
fn the_first_entry_opens_it_without_a_list() {
    for what in [json!({"login": {"with": "github"}}), json!("join")] {
        let kept = Kept::with(&format!("{READY}; cat >/dev/null"), false);
        kept.keeper.wake();
        let account = kept.keeper.ask(1, &json!("account"));
        assert_eq!(account, Err(Unasked::NothingKept));
        assert_eq!(kept.times_opened(), 0);
        assert_eq!(kept.keeper.ask(2, &what), Ok(()));
        assert_eq!(kept.keeper.ask(3, &json!("account")), Ok(()));
        assert_eq!(kept.openings(), ["x--join"]);
    }
}

#[test]
fn what_is_kept_and_does_not_open_is_not_the_same_as_nothing_kept() {
    for name in ["computers.json", "you.json"] {
        let kept = Kept::with("exit 1", false);
        let account = kept.keeper.ask(1, &json!("account"));
        assert_eq!(account, Err(Unasked::NothingKept), "{name}");
        std::fs::write(kept.folder.join(name), "{}").unwrap();
        let account = kept.keeper.ask(2, &json!("account"));
        assert_eq!(account, Err(Unasked::NotOpen), "{name}");
    }
}

#[test]
fn with_a_list_but_no_bridge_the_account_still_answers() {
    let kept = Kept::with(&format!("{ONLY_TO_JOIN}; {READY}; cat >/dev/null"), true);
    let look = kept.keeper.ask(1, &json!("crossings"));
    assert_eq!(look, Err(Unasked::NotOpen));
    assert_eq!(kept.keeper.ask(2, &json!("account")), Ok(()));
    assert_eq!(kept.openings(), ["x", "x--join"]);
}

#[test]
fn starting_again_or_in_another_account_lets_the_next_login_reach_the_new_program() {
    let switched = json!({"switchedAccount": {"hasLeft": true}});
    for (asked, ended) in [
        ("startAgain", json!("startAgain")),
        ("switchAccount", switched),
    ] {
        let ended = json!({"ended": ended});
        let script = format!(
            r#"{READY}; if [ "$1" = --join ]; then read line; echo "$line" > "$KEPT/new"; cat >/dev/null; exit 0; fi
        read line; echo '{{"news":{{"errand":1,"what":{ended}}}}}';  sleep 0.3"#
        );
        let kept = Kept::with(&script, true);
        kept.keeper.wake();
        assert_eq!(kept.next(), Told::Ready);
        assert_eq!(kept.keeper.ask(1, &json!(asked)), Ok(()));
        assert_eq!(
            kept.next(),
            Told::News {
                errand: 1,
                what: ended
            }
        );
        let login = json!({"login": {"with": "github"}});
        assert_eq!(kept.keeper.ask(2, &login), Ok(()));
        assert_eq!(kept.next(), closed(Closing::NothingToDo, &[]));
        assert_eq!(kept.next(), Told::Ready);
        let started = Instant::now();
        let arrived = || std::fs::read_to_string(kept.folder.join("new")).unwrap_or_default();
        while !arrived().contains("login") && started.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(arrived().contains("login"));
        assert_eq!(kept.openings().last().map(String::as_str), Some("x--join"));
    }
}

#[test]
fn a_program_that_will_not_open_to_join_is_tried_once() {
    let kept = Kept::with("exit 3", false);
    let asked = Instant::now();
    assert_eq!(kept.keeper.ask(1, &json!("join")), Err(Unasked::NotOpen));
    assert!(asked.elapsed() < Duration::from_secs(5));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(kept.openings(), ["x--join"]);
}

#[test]
fn a_program_that_is_not_there_answers_without_waiting() {
    for has_list in [false, true] {
        let kept = Kept::running("/nowhere/bridge-host", "", has_list);
        let asked = Instant::now();
        assert_eq!(kept.keeper.ask(1, &json!("join")), Err(Unasked::NotOpen));
        assert!(asked.elapsed() < Duration::from_secs(5), "{has_list}");
    }
}

#[test]
fn a_program_that_opens_again_still_knows_the_screen_is_seen() {
    let script = format!(
        r#"{READY}; for i in 1 2; do read line; echo "$line" >> "$KEPT/heard"; done; exit 1"#
    );
    let kept = Kept::with(&script, true);
    kept.keeper.watch(true);
    kept.keeper.watch(true);
    kept.keeper.in_sight(true);
    kept.keeper.wake();
    for _ in 0..2 {
        assert_eq!(kept.next(), Told::Ready);
        assert_eq!(kept.next(), closed(Closing::HostGone, &[]));
    }
    kept.keeper.stop();
    let heard = std::fs::read_to_string(kept.folder.join("heard")).unwrap();
    assert!(heard.starts_with(&"{\"watch\":true}\n{\"inSight\":true}\n".repeat(2)));
}

#[test]
fn leaving_the_screen_is_said_once_to_the_open_program() {
    let script = format!(
        r#"{READY}; for i in 1 2 3 4; do read line; echo "$line" >> "$KEPT/heard"; done
        echo '{{"path":{{"how":"none"}}}}'; echo '{{"reach":{{"server":"ok"}}}}'; cat >/dev/null"#
    );
    let kept = Kept::with(&script, true);
    kept.keeper.wake();
    assert_eq!(kept.next(), Told::Ready);
    for is_watched in [true, true, false] {
        kept.keeper.watch(is_watched);
        kept.keeper.in_sight(is_watched);
    }
    assert_eq!(kept.next(), Told::Path(json!({"how": "none"})));
    assert_eq!(kept.next(), Told::Reach(json!({"server": "ok"})));
    let heard = std::fs::read_to_string(kept.folder.join("heard")).unwrap();
    let said = [true, false].map(|it| format!("{{\"watch\":{it}}}\n{{\"inSight\":{it}}}\n"));
    assert_eq!(heard, said.concat());
}
