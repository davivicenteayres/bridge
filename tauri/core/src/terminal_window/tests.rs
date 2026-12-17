use std::sync::Mutex;

use super::*;
use crate::command::CommandResult;
use crate::fake::FakeRunner;
use crate::sessions::State;

const HELPER: &str = "C:\\Program Files\\Bridge\\bridge.exe";
const OPEN: &str = "9e0f1a2b-0000-4000-8000-000000000002";
const BACKGROUND: &str = "4c86d518-0000-4000-8000-000000000001";

#[derive(Default)]
struct Fronts {
    seen: Mutex<Vec<isize>>,
    refused: bool,
    broken: bool,
}

impl WindowFront for Fronts {
    fn bring(&self, window: isize) -> Result<bool, String> {
        self.seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(window);
        if self.broken {
            return Err(NOT_FOUND.to_owned());
        }
        Ok(!self.refused)
    }
}

impl Fronts {
    fn seen(&self) -> Vec<isize> {
        self.seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

fn session(id: &str, kind: Kind, pid: Option<i64>) -> Session {
    Session {
        short_id: (kind == Kind::Background).then(|| id[..8].to_owned()),
        session_id: Some(id.to_owned()),
        name: Some("side-project-b1".to_owned()),
        cwd: "C:\\Users\\dev\\code\\side-project".to_owned(),
        kind,
        state: Some(State::Working),
        pid,
        status: None,
        waiting_for: None,
        started_at_ms: 1.0,
    }
}

fn list() -> SessionList {
    SessionList {
        computer: Computer::Windows,
        sessions: vec![
            session(BACKGROUND, Kind::Background, Some(41)),
            session(OPEN, Kind::Interactive, Some(4242)),
        ],
        problem: None,
    }
}

fn ask<'a>(list: &'a SessionList, session_id: &'a str) -> WindowAsk<'a> {
    WindowAsk {
        computer: Computer::Windows,
        helper: Some(HELPER),
        list,
        session_id,
    }
}

fn answering(stdout: &str) -> FakeRunner {
    FakeRunner::in_order([CommandResult::success(stdout)])
}

#[tokio::test]
async fn an_open_session_asks_the_helper_for_its_window_and_brings_it_to_the_front() {
    let runner = answering("window 263174\n");
    let fronts = Fronts::default();
    let list = list();
    assert_eq!(
        go_to_terminal(&ask(&list, OPEN), &runner, &fronts).await,
        Ok("Trouxe o terminal de side-project-b1.".to_owned())
    );
    let calls = runner.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].executable, HELPER);
    assert_eq!(calls[0].arguments, ["--console-window", "4242"]);
    assert_eq!(fronts.seen(), [263_174]);
}

#[tokio::test]
async fn what_the_helper_says_becomes_a_sentence_and_nothing_is_brought() {
    let cases = [
        ("none\n", NOT_FOUND),
        ("denied\n", ELEVATED),
        ("gone\n", SESSION_GONE),
        ("failed\n", NOT_FOUND),
        ("window 0\n", NOT_FOUND),
        ("window abc\n", NOT_FOUND),
        ("window 12 13\n", NOT_FOUND),
        ("", NOT_FOUND),
    ];
    let list = list();
    for (stdout, why) in cases {
        let fronts = Fronts::default();
        assert_eq!(
            go_to_terminal(&ask(&list, OPEN), &answering(stdout), &fronts).await,
            Err(why.to_owned()),
            "{stdout:?}"
        );
        assert!(fronts.seen().is_empty());
    }
}

#[tokio::test]
async fn a_helper_that_fails_or_hangs_is_a_window_not_found() {
    let list = list();
    let hung = CommandResult {
        timed_out: true,
        ..CommandResult::success("window 7\n")
    };
    for result in [CommandResult::failure(1, "boom"), hung] {
        let fronts = Fronts::default();
        let runner = FakeRunner::in_order([result]);
        assert_eq!(
            go_to_terminal(&ask(&list, OPEN), &runner, &fronts).await,
            Err(NOT_FOUND.to_owned())
        );
        assert!(fronts.seen().is_empty());
    }
}

#[tokio::test]
async fn a_window_that_windows_keeps_in_the_back_says_it_is_blinking() {
    let list = list();
    let fronts = Fronts {
        refused: true,
        ..Fronts::default()
    };
    assert_eq!(
        go_to_terminal(&ask(&list, OPEN), &answering("window 9\n"), &fronts).await,
        Err(NOT_IN_FRONT.to_owned())
    );
    let broken = Fronts {
        broken: true,
        ..Fronts::default()
    };
    assert_eq!(
        go_to_terminal(&ask(&list, OPEN), &answering("window 9\n"), &broken).await,
        Err(NOT_FOUND.to_owned())
    );
}

#[tokio::test]
async fn anything_else_is_refused_before_the_helper_runs() {
    let list = list();
    let broken = SessionList {
        problem: Some("O claude não respondeu.".to_owned()),
        ..list.clone()
    };
    let closed = SessionList {
        sessions: vec![session(OPEN, Kind::Interactive, None)],
        ..list.clone()
    };
    let odd_pid = SessionList {
        sessions: vec![session(OPEN, Kind::Interactive, Some(-3))],
        ..list.clone()
    };
    let mut mac = ask(&list, OPEN);
    mac.computer = Computer::Mac;
    let mut without = ask(&list, OPEN);
    without.helper = None;
    let cases = [
        (mac, ONLY_ON_WINDOWS.to_owned()),
        (
            ask(&list, "9e0f1a2b & calc"),
            "Sessão inválida: 9e0f1a2b & calc".to_owned(),
        ),
        (ask(&list, "--help"), "Sessão inválida: --help".to_owned()),
        (ask(&list, BACKGROUND), SESSION_GONE.to_owned()),
        (
            ask(&list, "0123abcd-0000-4000-8000-000000000009"),
            SESSION_GONE.to_owned(),
        ),
        (ask(&broken, OPEN), "O claude não respondeu.".to_owned()),
        (ask(&closed, OPEN), SESSION_GONE.to_owned()),
        (ask(&odd_pid, OPEN), SESSION_GONE.to_owned()),
        (without, NOT_FOUND.to_owned()),
    ];
    for (asked, why) in cases {
        let runner = FakeRunner::in_order([]);
        let fronts = Fronts::default();
        assert_eq!(go_to_terminal(&asked, &runner, &fronts).await, Err(why));
        assert_eq!(runner.calls(), []);
        assert!(fronts.seen().is_empty());
    }
}

#[test]
fn the_helper_answers_one_word_per_outcome_and_reads_back_what_it_wrote() {
    let cases = [
        (Ok(Some(263_174)), ConsoleWindow::Window(263_174)),
        (Ok(Some(0)), ConsoleWindow::NoWindow),
        (Ok(None), ConsoleWindow::NoWindow),
        (Err(Some(6)), ConsoleWindow::NoWindow),
        (Err(Some(5)), ConsoleWindow::Elevated),
        (Err(Some(87)), ConsoleWindow::Gone),
        (Err(Some(31)), ConsoleWindow::Failed),
        (Err(None), ConsoleWindow::Failed),
    ];
    for (found, outcome) in cases {
        assert_eq!(ConsoleWindow::of(found), outcome);
        assert_eq!(ConsoleWindow::read(&outcome.line()), outcome);
    }
    assert_eq!(ConsoleWindow::Window(-5).line(), "window -5");
}

#[test]
fn only_the_flag_first_with_one_process_id_asks_for_a_console_window() {
    let args = |words: &[&str]| {
        std::iter::once("bridge.exe".to_owned())
            .chain(words.iter().map(|word| (*word).to_owned()))
            .collect::<Vec<_>>()
    };
    assert_eq!(console_window_asked(args(&[])), None);
    assert_eq!(console_window_asked(args(&["--demo"])), None);
    assert_eq!(
        console_window_asked(args(&["--demo", "--console-window", "12"])),
        None
    );
    assert_eq!(
        console_window_asked(args(&["--console-window", "4242"])),
        Some(Some(4242))
    );
    for odd in [
        &["--console-window"][..],
        &["--console-window", ""],
        &["--console-window", "0"],
        &["--console-window", "-1"],
        &["--console-window", "+12"],
        &["--console-window", "4294967295"],
        &["--console-window", "4294967296"],
        &["--console-window", "12", "13"],
        &["--console-window", "12; calc"],
    ] {
        assert_eq!(console_window_asked(args(odd)), Some(None), "{odd:?}");
    }
}

#[test]
fn only_a_live_session_open_in_a_terminal_on_windows_goes_to_its_terminal() {
    let open = session(OPEN, Kind::Interactive, Some(4242));
    assert!(goes_to_terminal(&open, Computer::Windows));
    assert!(!goes_to_terminal(&open, Computer::Mac));
    assert!(!goes_to_terminal(
        &session(BACKGROUND, Kind::Background, Some(41)),
        Computer::Windows
    ));
    assert!(!goes_to_terminal(
        &session(OPEN, Kind::Interactive, None),
        Computer::Windows
    ));
    assert!(!goes_to_terminal(
        &session(OPEN, Kind::Interactive, Some(0)),
        Computer::Windows
    ));
    let mut nameless = open.clone();
    nameless.session_id = None;
    assert!(!goes_to_terminal(&nameless, Computer::Windows));
    let mut odd = open;
    odd.session_id = Some("not-a-session".to_owned());
    assert!(!goes_to_terminal(&odd, Computer::Windows));
}
