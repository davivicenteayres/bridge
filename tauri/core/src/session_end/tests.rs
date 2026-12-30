use std::sync::{Arc, Mutex, PoisonError};

use super::*;
use crate::claude::ClaudeHost;
use crate::fake::{Call, FakeRunner};

const KIWI: &str = "/opt/kiwi/bin/kiwi";
const SESSION: &str = "4c86d518-b982-4015-a022-6f47f914e501";
const TOKEN: &str = "tok-b1-0123456789abcdef";

#[derive(Default)]
struct World {
    alive: bool,
    listed: bool,
    with_seat: bool,
    fail: Vec<&'static str>,
    log: Vec<String>,
}

type Shared = Arc<Mutex<World>>;

fn entry(world: &World) -> String {
    let pid = if world.alive { r#""pid":4242,"# } else { "" };
    let state = if world.alive { "working" } else { "done" };
    format!(
        r#"{{{pid}"id":"aa11bb22","cwd":"/Users/dev/code/side-project","kind":"background","startedAt":1797268338669,"sessionId":"{SESSION}","name":"side-project-b1","state":"{state}"}}"#
    )
}

fn seats(world: &World) -> String {
    let seat = if world.with_seat {
        format!(
            r#"{{"channel":"side-project","handle":"b1","folder":"/Users/dev/code/side-project","pid":4242,"session":"{SESSION}","running":true}}"#
        )
    } else {
        String::new()
    };
    format!(r#"{{"version":1,"seats":[{seat}]}}"#)
}

fn answer(world: &mut World, call: &Call) -> CommandResult {
    let (program, words) = if call.executable == crate::claude::LOGIN_SHELL {
        ("claude", call.arguments.iter().skip(6).cloned().collect())
    } else {
        ("kiwi", call.arguments.clone())
    };
    let mut line = format!("{program} {}", words.join(" "));
    for (name, value) in &call.env {
        assert_eq!(name, SEAT_TOKEN);
        line.push_str(&format!(" [token {}]", value.reveal()));
    }
    let failing = world.fail.iter().any(|step| line.starts_with(step));
    if program == "claude" && words.first().map(String::as_str) == Some("agents") {
        let listed = if world.listed {
            entry(world)
        } else {
            String::new()
        };
        return CommandResult::success(format!("[{listed}]"));
    }
    world.log.push(line);
    if failing {
        return CommandResult::failure(1, "não deu");
    }
    match words
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["seat", "list", ..] => CommandResult::success(seats(world)),
        [.., "seat", "hold"] => CommandResult::success(format!("held @b1\n{TOKEN}\n")),
        ["stop", _] => {
            world.alive = false;
            CommandResult::success("")
        }
        ["rm", _] => {
            world.listed = false;
            CommandResult::success("")
        }
        _ => CommandResult::success(""),
    }
}

fn world(alive: bool, with_seat: bool, fail: &[&'static str]) -> Shared {
    Arc::new(Mutex::new(World {
        alive,
        listed: true,
        with_seat,
        fail: fail.to_vec(),
        log: Vec::new(),
    }))
}

fn tools(shared: &Shared, kiwi: Option<&str>) -> (Sessions, Kiwi) {
    let inside = Arc::clone(shared);
    let runner = Arc::new(FakeRunner::new(move |call| {
        answer(
            &mut inside.lock().unwrap_or_else(PoisonError::into_inner),
            call,
        )
    }));
    let host = ClaudeHost::new(Computer::Mac, Some("/opt/claude".to_owned()));
    (
        Sessions::new(host, runner.clone()),
        Kiwi::new(kiwi.map(str::to_owned), runner),
    )
}

async fn end_in(shared: &Shared, kiwi: Option<&str>) -> EndOutcome {
    let (sessions, kiwi) = tools(shared, kiwi);
    let listed = sessions.list().await;
    let session = listed
        .sessions
        .first()
        .cloned()
        .expect("the session is listed");
    end(&sessions, &kiwi, &session).await
}

fn log(shared: &Shared) -> Vec<String> {
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .log
        .clone()
}

fn removed(freed: Option<&str>) -> EndOutcome {
    EndOutcome {
        state: EndState::Removed,
        freed_seat: freed.map(str::to_owned),
        seat_problem: None,
    }
}

fn session(alive: bool, short_id: Option<&str>, kind: Kind) -> Session {
    Session {
        short_id: short_id.map(str::to_owned),
        session_id: Some(SESSION.to_owned()),
        name: Some("side-project-b1".to_owned()),
        cwd: "/Users/dev/code/side-project".to_owned(),
        kind,
        state: None,
        pid: alive.then_some(4242),
        status: None,
        waiting_for: None,
        started_at_ms: 0.0,
    }
}

fn b1() -> ChannelSeat {
    ChannelSeat {
        channel: "side-project".to_owned(),
        handle: "b1".to_owned(),
        folder: String::new(),
        pid: Some(4242),
        session: Some(SESSION.to_owned()),
        running: true,
        role: None,
        state: None,
        task: None,
        gate: None,
        link: None,
        stale: false,
    }
}

#[tokio::test]
async fn the_seat_is_held_before_the_stop_and_released_after_the_removal() {
    let shared = world(true, true, &[]);
    assert_eq!(end_in(&shared, Some(KIWI)).await, removed(Some("b1")));
    assert_eq!(
        log(&shared),
        [
            "kiwi seat list --all --json",
            "kiwi -c side-project --as b1 seat hold",
            "claude stop aa11bb22",
            "claude rm aa11bb22",
            &format!("kiwi -c side-project --as b1 seat release [token {TOKEN}]"),
        ]
    );
}

#[tokio::test]
async fn the_token_never_goes_on_the_command_line() {
    let shared = world(true, true, &[]);
    let (sessions, kiwi) = tools(&shared, Some(KIWI));
    let session = sessions.list().await.sessions.remove(0);
    let runner_log = log(&shared);
    assert!(runner_log.is_empty());
    end(&sessions, &kiwi, &session).await;
    for line in log(&shared) {
        let before_env = line.split(" [token").next().unwrap_or_default();
        assert!(!before_env.contains(TOKEN), "{line}");
    }
}

#[tokio::test]
async fn when_the_seat_cannot_be_held_nothing_stops() {
    let shared = world(true, true, &["kiwi -c side-project --as b1 seat hold"]);
    let outcome = end_in(&shared, Some(KIWI)).await;
    let EndState::Failed(SessionError::Failed(why)) = &outcome.state else {
        panic!("should fail: {outcome:?}");
    };
    assert!(
        why.starts_with("Não consegui segurar o assento de @b1"),
        "{why}"
    );
    assert!(why.ends_with("O agente não parou."), "{why}");
    assert!(!log(&shared).iter().any(|line| line.starts_with("claude")));
}

#[tokio::test]
async fn when_the_seat_cannot_be_held_a_stopped_session_says_it_stays_listed() {
    let shared = world(false, true, &["kiwi -c side-project --as b1 seat hold"]);
    let outcome = end_in(&shared, Some(KIWI)).await;
    let EndState::Failed(SessionError::Failed(why)) = &outcome.state else {
        panic!("should fail: {outcome:?}");
    };
    assert!(why.ends_with("O agente continua na lista."), "{why}");
    assert!(!why.contains("não parou"), "{why}");
    assert!(
        !log(&shared)
            .iter()
            .any(|line| line.starts_with("claude rm"))
    );
}

#[tokio::test]
async fn a_hold_without_a_token_also_stops_nothing() {
    let shared = world(true, true, &[]);
    let inside = Arc::clone(&shared);
    let runner = Arc::new(FakeRunner::new(move |call| {
        if call
            .arguments
            .ends_with(&["seat".to_owned(), "hold".to_owned()])
        {
            return CommandResult::success("held\n");
        }
        answer(
            &mut inside.lock().unwrap_or_else(PoisonError::into_inner),
            call,
        )
    }));
    let host = ClaudeHost::new(Computer::Mac, Some("/opt/claude".to_owned()));
    let sessions = Sessions::new(host, runner.clone());
    let kiwi = Kiwi::new(Some(KIWI.to_owned()), runner);
    let session = sessions.list().await.sessions.remove(0);
    let outcome = end(&sessions, &kiwi, &session).await;
    assert_eq!(
        outcome.state,
        EndState::Failed(SessionError::Failed(
            "Não consegui segurar o assento de @b1 (O kiwi não devolveu o token do assento de @b1.). O agente não parou."
                .to_owned()
        ))
    );
    assert!(!log(&shared).iter().any(|line| line.starts_with("claude")));
}

#[tokio::test]
async fn when_the_seats_cannot_be_read_nothing_stops() {
    let shared = world(true, true, &["kiwi seat list"]);
    let outcome = end_in(&shared, Some(KIWI)).await;
    let EndState::Failed(SessionError::Failed(why)) = &outcome.state else {
        panic!("should fail: {outcome:?}");
    };
    assert!(why.starts_with("Não li os assentos do canal"), "{why}");
    assert!(why.ends_with("pra o canal não acordá-lo depois."), "{why}");
    assert_eq!(log(&shared), ["kiwi seat list --all --json"]);
}

#[tokio::test]
async fn without_kiwi_on_the_computer_the_session_still_stops() {
    let shared = world(true, true, &[]);
    assert_eq!(end_in(&shared, None).await, removed(None));
    assert_eq!(log(&shared), ["claude stop aa11bb22", "claude rm aa11bb22"]);
}

#[tokio::test]
async fn a_session_without_a_seat_is_neither_held_nor_released() {
    let shared = world(true, false, &[]);
    assert_eq!(end_in(&shared, Some(KIWI)).await, removed(None));
    assert_eq!(
        log(&shared),
        [
            "kiwi seat list --all --json",
            "claude stop aa11bb22",
            "claude rm aa11bb22"
        ]
    );
}

#[tokio::test]
async fn when_the_stop_fails_the_seat_goes_back_to_the_session() {
    let shared = world(true, true, &["claude stop"]);
    let outcome = end_in(&shared, Some(KIWI)).await;
    assert_eq!(
        outcome.state,
        EndState::Failed(SessionError::Failed(
            "Parar o agente saiu com erro 1: não deu".to_owned()
        ))
    );
    assert_eq!(
        log(&shared)[3..],
        [format!(
            "kiwi -c side-project --as b1 seat bind --harness claude --session {SESSION} [token {TOKEN}]"
        )]
    );
}

#[tokio::test]
async fn when_the_removal_is_refused_the_stopped_session_stays_listed_and_the_seat_is_freed() {
    let shared = world(true, true, &["claude rm"]);
    let outcome = end_in(&shared, Some(KIWI)).await;
    assert_eq!(
        outcome.state,
        EndState::StoppedButListed("o claude saiu com erro 1: não deu".to_owned())
    );
    assert_eq!(outcome.freed_seat.as_deref(), Some("b1"));
}

#[tokio::test]
async fn when_the_removal_of_a_stopped_session_fails_the_seat_goes_back() {
    let shared = world(false, true, &["claude rm"]);
    let outcome = end_in(&shared, Some(KIWI)).await;
    assert!(matches!(outcome.state, EndState::Failed(_)), "{outcome:?}");
    let steps = log(&shared);
    assert!(!steps.iter().any(|line| line.starts_with("claude stop")));
    assert!(
        steps
            .last()
            .is_some_and(|line| line.contains("seat bind --harness claude")),
        "{steps:?}"
    );
}

#[tokio::test]
async fn a_session_that_no_longer_runs_is_only_taken_off_the_list() {
    let shared = world(false, false, &[]);
    assert_eq!(end_in(&shared, Some(KIWI)).await, removed(None));
    assert_eq!(
        log(&shared),
        ["kiwi seat list --all --json", "claude rm aa11bb22"]
    );
}

#[tokio::test]
async fn when_the_release_fails_the_seat_stays_held_and_the_screen_says_so() {
    let shared = world(true, true, &["kiwi -c side-project --as b1 seat release"]);
    let outcome = end_in(&shared, Some(KIWI)).await;
    assert_eq!(outcome.state, EndState::Removed);
    assert_eq!(outcome.freed_seat, None);
    assert_eq!(
        outcome.seat_problem.as_deref(),
        Some(
            "O assento de @b1 ficou segurado, sem agente (Soltar o assento de @b1 saiu com erro 1: não deu). \
             Pra soltar, rode no terminal do Mac: kiwi -c side-project --as b1 seat release --stale --force"
        )
    );
}

#[test]
fn on_windows_the_release_command_is_for_powershell() {
    assert_eq!(
        release_command("side-project", "b1", Computer::Windows),
        r#"& "$env:USERPROFILE\.kiwi\bin\kiwi.exe" -c side-project --as b1 seat release --stale --force"#
    );
}

#[tokio::test]
async fn a_session_the_bridge_does_not_recognize_is_refused_before_anything_runs() {
    let shared = world(true, true, &[]);
    let (sessions, kiwi) = tools(&shared, Some(KIWI));
    for wrong in [
        session(true, None, Kind::Background),
        session(true, Some("-h"), Kind::Background),
        session(true, Some("AA11BB22"), Kind::Background),
        session(true, Some("aa11bb22"), Kind::Interactive),
    ] {
        let outcome = end(&sessions, &kiwi, &wrong).await;
        assert_eq!(
            outcome.state,
            EndState::Failed(SessionError::Invalid(
                "Esse agente não tem um id que a Bridge reconheça.".to_owned()
            ))
        );
    }
    assert!(log(&shared).is_empty());
}

#[tokio::test]
async fn a_bad_seat_name_is_never_passed_to_kiwi() {
    let shared = world(true, true, &[]);
    let (_, kiwi) = tools(&shared, Some(KIWI));
    let mut seat = b1();
    seat.handle = "--all".to_owned();
    let error = kiwi.hold(&seat, "/Users/dev").await.unwrap_err();
    assert_eq!(
        error,
        SessionError::Invalid("Assento inválido: side-project @--all".to_owned())
    );
    assert!(log(&shared).is_empty());
}

#[test]
fn the_confirmation_says_the_seat_is_freed_and_not_woken() {
    let seat = b1();
    let shown = confirmation(
        &session(true, Some("aa11bb22"), Kind::Background),
        Computer::Windows,
        Some(&seat),
    );
    assert_eq!(shown.title, "Parar o agente side-project-b1?");
    assert_eq!(shown.action, "Parar");
    assert_eq!(
        shown.message,
        "O agente para no Windows e sai da lista. \
         A conversa fica guardada: dá pra voltar a ela com claude --resume. \
         Se ele abriu um worktree e não há nada sem push, o worktree sai junto. \
         O assento de @b1 no canal side-project fica livre, e o canal não acorda o agente."
    );
}

#[test]
fn without_a_seat_the_confirmation_does_not_talk_about_one() {
    let shown = confirmation(
        &session(false, Some("aa11bb22"), Kind::Background),
        Computer::Mac,
        None,
    );
    assert_eq!(shown.title, "Tirar da lista o agente side-project-b1?");
    assert!(
        shown
            .message
            .starts_with("O agente não está mais rodando no Mac. Ele sai da lista.")
    );
    assert!(!shown.message.contains("assento"));
}

#[test]
fn the_notice_tells_what_happened() {
    let alive = session(true, Some("aa11bb22"), Kind::Background);
    assert_eq!(
        notice(&removed(Some("b1")), &alive, Computer::Windows),
        "O agente side-project-b1 saiu da lista do Windows. O assento de @b1 ficou livre."
    );
    let listed = EndOutcome {
        state: EndState::StoppedButListed("ocupada".to_owned()),
        freed_seat: None,
        seat_problem: Some("O assento ficou.".to_owned()),
    };
    assert_eq!(
        notice(&listed, &alive, Computer::Mac),
        "O agente side-project-b1 parou, mas continua na lista: ocupada O assento ficou."
    );
    let failed = EndOutcome::failed(SessionError::Failed("não deu".to_owned()));
    assert_eq!(
        notice(&failed, &alive, Computer::Mac),
        "Não parei o agente side-project-b1: não deu"
    );
}

#[test]
fn a_removal_that_fails_says_the_session_stays_listed_and_why_never_that_it_did_not_stop() {
    let stopped = session(false, Some("0b03f76f"), Kind::Background);
    let failed = EndOutcome::failed(SessionError::Failed(
        "o claude saiu com erro 1: couldn't remove 0b03f76f".to_owned(),
    ));
    let text = notice(&failed, &stopped, Computer::Windows);
    assert_eq!(
        text,
        "Não tirei o agente side-project-b1 da lista: o claude saiu com erro 1: couldn't remove 0b03f76f"
    );
    assert!(!text.contains("parei"));
}

#[test]
fn a_held_seat_never_shows_its_token() {
    let held = HeldSeat {
        channel: "side-project".to_owned(),
        handle: "b1".to_owned(),
        token: Secret::new(TOKEN),
    };
    let shown = format!("{held:?}");
    assert!(!shown.contains(TOKEN), "{shown}");
}

#[test]
fn the_report_marks_anything_short_of_a_clean_removal_as_a_problem() {
    let alive = session(true, Some("aa11bb22"), Kind::Background);
    assert!(!report(&removed(Some("b1")), &alive, Computer::Mac).problem);
    let stuck = EndOutcome {
        seat_problem: Some("O assento ficou.".to_owned()),
        ..removed(None)
    };
    assert!(report(&stuck, &alive, Computer::Mac).problem);
    let failed = EndOutcome::failed(SessionError::Failed("não deu".to_owned()));
    assert!(report(&failed, &alive, Computer::Mac).problem);
}

#[tokio::test]
async fn a_session_is_found_by_its_short_id() {
    let shared = world(true, true, &[]);
    let (sessions, _) = tools(&shared, Some(KIWI));
    let listed = sessions.list().await;
    assert_eq!(
        find(&listed, "aa11bb22").and_then(|found| found.name.as_deref()),
        Some("side-project-b1")
    );
    assert!(find(&listed, "bb22cc33").is_none());
}

#[tokio::test]
async fn channels_answers_only_when_kiwi_lists_the_seats() {
    let listing = Arc::new(FakeRunner::new(|_| {
        CommandResult::success(r#"{"version":1,"seats":[]}"#)
    }));
    assert!(
        Kiwi::new(Some(KIWI.to_owned()), listing.clone())
            .answers()
            .await
    );
    let calls = listing.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].executable, KIWI);
    assert_eq!(calls[0].arguments, ["seat", "list", "--all", "--json"]);

    let broken = Arc::new(FakeRunner::new(|_| {
        CommandResult::failure(1, "sem conexão")
    }));
    assert!(!Kiwi::new(Some(KIWI.to_owned()), broken).answers().await);

    let strange = Arc::new(FakeRunner::new(|_| CommandResult::success("não é json")));
    assert!(!Kiwi::new(Some(KIWI.to_owned()), strange).answers().await);

    let nobody = Arc::new(FakeRunner::new(|_| CommandResult::success("{}")));
    assert!(!Kiwi::new(None, nobody.clone()).answers().await);
    assert!(nobody.calls().is_empty());
}
