use std::sync::{Arc, Mutex, PoisonError};

use super::*;
use crate::claude::ClaudeHost;
use crate::command::CommandResult;
use crate::fake::{Call, FakeRunner};

const KIWI: &str = "/opt/kiwi/bin/kiwi";
const SESSION: &str = "4c86d518-b982-4015-a022-6f47f914e501";

#[derive(Default)]
struct World {
    alive: bool,
    listed: bool,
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

fn answer(world: &mut World, call: &Call) -> CommandResult {
    assert_eq!(call.executable, crate::claude::LOGIN_SHELL);
    let words: Vec<String> = call.arguments.iter().skip(6).cloned().collect();
    let line = format!("claude {}", words.join(" "));
    let failing = world.fail.iter().any(|step| line.starts_with(step));
    if words.first().map(String::as_str) == Some("agents") {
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

fn world(alive: bool, fail: &[&'static str]) -> Shared {
    Arc::new(Mutex::new(World {
        alive,
        listed: true,
        fail: fail.to_vec(),
        log: Vec::new(),
    }))
}

fn sessions(shared: &Shared) -> Sessions {
    let inside = Arc::clone(shared);
    let runner = Arc::new(FakeRunner::new(move |call| {
        answer(
            &mut inside.lock().unwrap_or_else(PoisonError::into_inner),
            call,
        )
    }));
    let host = ClaudeHost::new(Computer::Mac, Some("/opt/claude".to_owned()));
    Sessions::new(host, runner)
}

async fn end_in(shared: &Shared) -> EndState {
    let sessions = sessions(shared);
    let session = sessions.list().await.sessions.remove(0);
    end(&sessions, &session).await.state
}

fn log(shared: &Shared) -> Vec<String> {
    let world = shared.lock().unwrap_or_else(PoisonError::into_inner);
    world.log.clone()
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

#[tokio::test]
async fn the_session_stops_and_leaves_the_list() {
    let shared = world(true, &[]);
    assert_eq!(end_in(&shared).await, EndState::Removed);
    assert_eq!(log(&shared), ["claude stop aa11bb22", "claude rm aa11bb22"]);
}

#[tokio::test]
async fn when_the_stop_fails_nothing_else_runs() {
    let shared = world(true, &["claude stop"]);
    let why = "Parar o agente saiu com erro 1: não deu".to_owned();
    assert_eq!(
        end_in(&shared).await,
        EndState::Failed(SessionError::Failed(why))
    );
    assert_eq!(log(&shared), ["claude stop aa11bb22"]);
}

#[tokio::test]
async fn when_the_removal_is_refused_the_stopped_session_stays_listed() {
    let why = "o claude saiu com erro 1: não deu".to_owned();
    let shared = world(true, &["claude rm"]);
    assert_eq!(
        end_in(&shared).await,
        EndState::StoppedButListed(why.clone())
    );
    let shared = world(false, &["claude rm"]);
    assert_eq!(
        end_in(&shared).await,
        EndState::Failed(SessionError::Failed(why))
    );
}

#[tokio::test]
async fn whoever_works_in_a_claude_worktree_stops_but_never_leaves_the_list() {
    let home = std::env::temp_dir().join(format!("bridge-end-{}", std::process::id()));
    let job = home.join(".claude/jobs/aa11bb22");
    std::fs::create_dir_all(&job).unwrap();
    for state in [r#"{"worktreePath":"/x"}"#, "{"] {
        std::fs::write(job.join("state.json"), state).unwrap();
        for alive in [true, false] {
            let shared = world(alive, &[]);
            let inside = Arc::clone(&shared);
            let runner = FakeRunner::new(move |call| {
                let mut world = inside.lock().unwrap_or_else(PoisonError::into_inner);
                answer(&mut world, call)
            });
            let mut host = ClaudeHost::new(Computer::Mac, Some("/opt/claude".to_owned()));
            host.home = Some(home.to_string_lossy().into_owned());
            let sessions = Sessions::new(host, Arc::new(runner));
            let session = sessions.list().await.sessions.remove(0);
            let ended = end(&sessions, &session).await;
            let why = crate::sessions::IN_A_WORKTREE.to_owned();
            let expected = if alive {
                EndState::StoppedButListed(why)
            } else {
                EndState::Failed(SessionError::Failed(why))
            };
            assert_eq!(ended.state, expected);
            assert!(!log(&shared).iter().any(|line| line.contains("claude rm")));
        }
    }
    std::fs::remove_dir_all(home).unwrap();
}

#[tokio::test]
async fn a_session_that_no_longer_runs_is_only_taken_off_the_list() {
    let shared = world(false, &[]);
    assert_eq!(end_in(&shared).await, EndState::Removed);
    assert_eq!(log(&shared), ["claude rm aa11bb22"]);
}

#[tokio::test]
async fn a_session_the_bridge_does_not_recognize_is_refused_before_anything_runs() {
    let shared = world(true, &[]);
    let sessions = sessions(&shared);
    for wrong in [
        session(true, None, Kind::Background),
        session(true, Some("-h"), Kind::Background),
        session(true, Some("AA11BB22"), Kind::Background),
        session(true, Some("aa11bb22"), Kind::Interactive),
    ] {
        let outcome = end(&sessions, &wrong).await;
        assert_eq!(
            outcome.state,
            EndState::Failed(SessionError::Invalid(
                "Esse agente não tem um id que a Bridge reconheça.".to_owned()
            ))
        );
    }
    assert!(log(&shared).is_empty());
}

#[test]
fn the_confirmation_says_what_stops_and_what_stays() {
    let shown = confirmation(
        &session(true, Some("aa11bb22"), Kind::Background),
        Computer::Windows,
    );
    assert_eq!(shown.title, "Parar o agente side-project-b1?");
    assert_eq!(shown.action, "Parar");
    assert_eq!(
        shown.message,
        "O agente para no Windows e sai da lista. \
         A conversa fica guardada: dá pra voltar a ela com claude --resume. \
         Se ele trabalha num worktree do Claude, continua na lista, parado, pra não perder o que está lá."
    );
}

#[test]
fn the_confirmation_of_one_that_no_longer_runs_says_so() {
    let shown = confirmation(
        &session(false, Some("aa11bb22"), Kind::Background),
        Computer::Mac,
    );
    assert_eq!(shown.title, "Tirar da lista o agente side-project-b1?");
    assert!(
        shown
            .message
            .starts_with("O agente não está mais rodando no Mac. Ele sai da lista.")
    );
}

#[test]
fn the_notice_tells_what_happened() {
    let removed = EndOutcome {
        state: EndState::Removed,
    };
    let alive = session(true, Some("aa11bb22"), Kind::Background);
    assert_eq!(
        notice(&removed, &alive, Computer::Windows),
        "O agente side-project-b1 saiu da lista do Windows."
    );
    let listed = EndOutcome {
        state: EndState::StoppedButListed("ocupada".to_owned()),
    };
    assert_eq!(
        notice(&listed, &alive, Computer::Mac),
        "O agente side-project-b1 parou, mas continua na lista: ocupada"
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
fn the_report_marks_anything_short_of_a_clean_removal_as_a_problem() {
    let alive = session(true, Some("aa11bb22"), Kind::Background);
    let ended = |state| report(&EndOutcome { state }, &alive, Computer::Mac).problem;
    assert!(!ended(EndState::Removed));
    assert!(ended(EndState::StoppedButListed("ocupada".to_owned())));
    let failed = EndOutcome::failed(SessionError::Failed("não deu".to_owned()));
    assert!(report(&failed, &alive, Computer::Mac).problem);
}

#[tokio::test]
async fn a_session_is_found_by_its_short_id() {
    let listed = sessions(&world(true, &[])).list().await;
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
