use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use super::{
    GameMode, ModeEvent, ModeStep, ModeTarget, ModeTiming, NO_KIWI, SeatKeeper, StepState,
    WindowsMode,
};
use crate::claude::ClaudeHost;
use crate::command::{CommandResult, Secret};
use crate::computer::Computer;
use crate::fake::{Call, FakeRunner};
use crate::history::{HistoryStore, ReturnState};
use crate::parked::{ParkedSessions, ParkedStore};
use crate::sessions::Sessions;

const CLAUDE: &str = r"C:\bin\claude.exe";
const KIWI: &str = r"C:\Users\dev\.kiwi\bin\kiwi.exe";
const TOKEN: &str = "kst_abcdefghij0123456789";
const BUILDER: &str = "4c86d518-b982-4015-a022-6f47f914e501";
const REVIEWER: &str = "9e0f1a2b-3c4d-4e5f-8a6b-7c8d9e0f1a2b";
const COPY: &str = "c9f0f45b-1a2b-4c3d-8e4f-5a6b7c8d9e0f";

#[derive(Clone)]
struct Live {
    session_id: &'static str,
    short_id: &'static str,
    name: &'static str,
    cwd: &'static str,
    alive: bool,
    failed: bool,
    busy_lists: usize,
}

#[derive(Default)]
struct World {
    sessions: Vec<Live>,
    seats: Vec<(&'static str, &'static str, &'static str)>,
    hold_fails: bool,
    resume_fails: Vec<&'static str>,
    resume_dies: Vec<&'static str>,
    resume_copies: Vec<&'static str>,
    forgotten: Vec<Live>,
    cancel_on_hold: Option<Arc<AtomicBool>>,
}

impl World {
    fn builder_working() -> Live {
        Live {
            session_id: BUILDER,
            short_id: "4c86d518",
            name: "side-project-b1",
            cwd: r"C:\Users\dev\code\side-project",
            alive: true,
            failed: false,
            busy_lists: 0,
        }
    }

    fn reviewer_asleep() -> Live {
        Live {
            session_id: REVIEWER,
            short_id: "9e0f1a2b",
            name: "web-server-rev",
            cwd: r"C:\Users\dev\code\work\web-server",
            alive: false,
            failed: false,
            busy_lists: 0,
        }
    }

    fn list(&mut self) -> CommandResult {
        let entries: Vec<String> = self
            .sessions
            .iter_mut()
            .map(|live| {
                let busy = live.busy_lists > 0;
                live.busy_lists = live.busy_lists.saturating_sub(1);
                let cwd = live.cwd.replace('\\', "\\\\");
                if live.failed {
                    format!(
                        r#"{{"id":"{}","cwd":"{cwd}","kind":"background","startedAt":1797261269617,"sessionId":"{}","name":"{}","state":"failed","status":"session not found"}}"#,
                        live.short_id, live.session_id, live.name
                    )
                } else if live.alive {
                    format!(
                        r#"{{"pid":4100,"id":"{}","cwd":"{cwd}","kind":"background","startedAt":1797261269617,"sessionId":"{}","name":"{}","status":"{}","state":"working"}}"#,
                        live.short_id,
                        live.session_id,
                        live.name,
                        if busy { "busy" } else { "idle" }
                    )
                } else {
                    format!(
                        r#"{{"id":"{}","cwd":"{cwd}","kind":"background","startedAt":1797261269617,"sessionId":"{}","name":"{}","state":"done"}}"#,
                        live.short_id, live.session_id, live.name
                    )
                }
            })
            .collect();
        CommandResult::success(format!("[{}]", entries.join(",")))
    }

    fn claude(&mut self, arguments: &[String]) -> CommandResult {
        let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
        match words.as_slice() {
            ["agents", "--json", "--all"] => self.list(),
            ["stop", short] => {
                for live in &mut self.sessions {
                    if live.short_id == *short {
                        live.alive = false;
                    }
                }
                CommandResult::success("stopped\n")
            }
            ["daemon", "stop", "--any"] => CommandResult::success(""),
            ["--resume", id, "--bg", ..] => {
                if self.resume_fails.contains(id) {
                    return CommandResult::failure(1, "não deu");
                }
                if let Some(gone) = self.forgotten.iter().find(|l| l.session_id == *id) {
                    let copy = Live {
                        session_id: COPY,
                        short_id: "c9f0f45b",
                        alive: true,
                        ..gone.clone()
                    };
                    let name = copy.name;
                    self.sessions.push(copy);
                    return CommandResult::success(format!(
                        "note: the flags you passed started a copy.\nbackgrounded · c9f0f45b · {name}\n"
                    ));
                }
                let dies = self.resume_dies.contains(id);
                let copies = self.resume_copies.contains(id);
                let Some(live) = self.sessions.iter_mut().find(|l| l.session_id == *id) else {
                    return CommandResult::failure(1, "agente desconhecido");
                };
                if dies {
                    live.failed = true;
                } else {
                    live.alive = true;
                }
                let (short_id, name) = (live.short_id, live.name);
                if copies {
                    let copy = Live {
                        session_id: COPY,
                        short_id: "c9f0f45b",
                        alive: true,
                        ..live.clone()
                    };
                    self.sessions.push(copy);
                    return CommandResult::success(format!(
                        "note: {short_id} is already running in the background, so this started a copy.\nbackgrounded · c9f0f45b · {name}\n"
                    ));
                }
                CommandResult::success(format!(
                    "note: woke session {short_id} with its saved options (--name).\nbackgrounded · {short_id} · {name}\n"
                ))
            }
            _ => CommandResult::failure(1, format!("claude {}", words.join(" "))),
        }
    }

    fn kiwi(&mut self, arguments: &[String]) -> CommandResult {
        let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
        match words.as_slice() {
            ["seat", "list", "--all", "--json"] => {
                let seats: Vec<String> = self
                    .seats
                    .iter()
                    .map(|(channel, handle, session)| {
                        format!(
                            r#"{{"channel":"{channel}","handle":"{handle}","session":"{session}","running":true}}"#
                        )
                    })
                    .collect();
                CommandResult::success(format!(r#"{{"version":1,"seats":[{}]}}"#, seats.join(",")))
            }
            ["-c", _, "--as", _, "seat", "hold"] => {
                if let Some(cancel) = &self.cancel_on_hold {
                    cancel.store(true, Ordering::SeqCst);
                }
                if self.hold_fails {
                    CommandResult::failure(3, "assento ocupado")
                } else {
                    CommandResult::success(format!("assento segurado\n{TOKEN}\n"))
                }
            }
            [
                "-c",
                _,
                "--as",
                _,
                "seat",
                "bind",
                "--harness",
                "claude",
                "--session",
                _,
            ] => CommandResult::success("ok\n"),
            _ => CommandResult::failure(1, format!("kiwi {}", words.join(" "))),
        }
    }
}

static FOLDERS: AtomicU64 = AtomicU64::new(0);

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let count = FOLDERS.fetch_add(1, Ordering::Relaxed);
        Self(std::env::temp_dir().join(format!(
            "kiwibridge-game-mode-{}-{count}",
            std::process::id()
        )))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            // Some tests never write anything, so the folder may not exist.
            drop(error);
        }
    }
}

struct Setup {
    mode: GameMode,
    runner: Arc<FakeRunner>,
    world: Arc<Mutex<World>>,
    store: ParkedStore,
    history: HistoryStore,
    _folder: Folder,
}

fn build(world: World, kiwi: bool) -> Setup {
    let world = Arc::new(Mutex::new(world));
    let answering = world.clone();
    let runner = Arc::new(FakeRunner::new(move |call: &Call| {
        let mut world = answering.lock().unwrap_or_else(PoisonError::into_inner);
        if call.executable == CLAUDE {
            world.claude(&call.arguments)
        } else if call.executable == KIWI {
            world.kiwi(&call.arguments)
        } else {
            CommandResult::failure(1, "programa desconhecido")
        }
    }));
    let host =
        ClaudeHost::new(Computer::Windows, Some(CLAUDE.to_owned())).with_folder_check(|_| true);
    let sessions = Sessions::new(host, runner.clone());
    let seats = SeatKeeper::new(runner.clone(), kiwi.then(|| KIWI.to_owned()));
    let folder = Folder::new();
    let store = ParkedStore::windows_in(&folder.0);
    let history = HistoryStore::in_data_dir(&folder.0);
    let mode = GameMode::new(
        sessions,
        seats,
        store.clone(),
        Some(HistoryStore::in_data_dir(&folder.0)),
    )
    .with_timing(ModeTiming {
        turn_wait: Duration::from_millis(200),
        poll_every: Duration::from_millis(5),
    });
    Setup {
        mode,
        runner,
        world,
        store,
        history,
        _folder: folder,
    }
}

fn two_sessions_one_seated() -> World {
    World {
        sessions: vec![World::builder_working(), World::reviewer_asleep()],
        seats: vec![("home", "wren", BUILDER)],
        ..World::default()
    }
}

async fn run(setup: &Setup, target: ModeTarget) -> (bool, Vec<ModeEvent>) {
    run_with(setup, target, &AtomicBool::new(false)).await
}

async fn run_with(
    setup: &Setup,
    target: ModeTarget,
    cancel: &AtomicBool,
) -> (bool, Vec<ModeEvent>) {
    let events = Mutex::new(Vec::new());
    let ok = setup
        .mode
        .switch(target, cancel, &|event| {
            events
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(event);
        })
        .await;
    (
        ok,
        events.into_inner().unwrap_or_else(PoisonError::into_inner),
    )
}

fn finished(events: &[ModeEvent]) -> String {
    events
        .iter()
        .find_map(|event| match event {
            ModeEvent::Finished { message, .. } => Some(message.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

fn last_state(events: &[ModeEvent], step: ModeStep) -> Option<StepState> {
    events.iter().rev().find_map(|event| match event {
        ModeEvent::Step { step: s, state } if *s == step => Some(state.clone()),
        _ => None,
    })
}

fn words(calls: &[Call], executable: &str) -> Vec<String> {
    calls
        .iter()
        .filter(|call| call.executable == executable)
        .map(|call| call.arguments.join(" "))
        .collect()
}

const GAME: ModeTarget = ModeTarget::Game { now: false };

#[tokio::test]
async fn freeing_parks_every_open_session_holds_the_seat_and_stops_what_runs() {
    let setup = build(two_sessions_one_seated(), true);
    let (ok, events) = run(&setup, GAME).await;
    assert!(ok, "{events:?}");
    assert_eq!(
        finished(&events),
        "O Windows está livre · 2 agentes guardados"
    );
    assert_eq!(
        events.first(),
        Some(&ModeEvent::Plan {
            steps: ModeStep::plan(GAME)
        })
    );

    let parked = setup
        .store
        .load()
        .ok()
        .flatten()
        .unwrap_or_else(|| ParkedSessions::new(crate::Stamp::from_unix(0), Vec::new()));
    let ids: Vec<&str> = parked
        .sessions
        .iter()
        .map(|s| s.session_id.as_str())
        .collect();
    assert_eq!(ids, [BUILDER, REVIEWER]);
    let seat = parked.sessions[0]
        .seat
        .clone()
        .unwrap_or_else(|| crate::ParkedSeat::new("", ""));
    assert_eq!(
        (
            seat.channel.as_str(),
            seat.handle.as_str(),
            seat.token.as_deref()
        ),
        ("home", "wren", Some(TOKEN))
    );
    assert_eq!(parked.sessions[1].seat, None);

    let calls = setup.runner.calls();
    let claude = words(&calls, CLAUDE);
    assert!(claude.contains(&"stop 4c86d518".to_owned()), "{claude:?}");
    assert!(!claude.contains(&"stop 9e0f1a2b".to_owned()), "{claude:?}");
    assert_eq!(claude.last().map(String::as_str), Some("daemon stop --any"));
    let hold = calls.iter().position(|c| {
        c.arguments
            .ends_with(&["seat".to_owned(), "hold".to_owned()])
    });
    let stop = calls
        .iter()
        .position(|c| c.arguments.first().map(String::as_str) == Some("stop"));
    assert!(
        hold < stop,
        "o assento é segurado antes de parar: {calls:?}"
    );
    let hold_call = &calls[hold.unwrap_or_default()];
    assert_eq!(
        hold_call.folder.as_deref(),
        Some(r"C:\Users\dev\code\side-project")
    );

    let history = setup.history.load();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].agents.len(), 2);
    assert!(
        history[0]
            .agents
            .iter()
            .all(|a| a.state == ReturnState::Pending)
    );
}

#[tokio::test]
async fn a_free_name_comes_back_with_an_agent_the_claude_forgot() {
    let mut builder = World::builder_working();
    builder.name = "revisão de textos";
    let setup = build(
        World {
            sessions: vec![builder],
            ..World::default()
        },
        true,
    );
    assert!(run(&setup, GAME).await.0);
    {
        let mut world = setup.world.lock().unwrap_or_else(PoisonError::into_inner);
        let builder = world.sessions.remove(0);
        world.forgotten.push(builder);
    }
    let (ok, events) = run(&setup, ModeTarget::Code).await;
    assert!(ok, "{events:?}");
    let resumed = setup.runner.calls();
    let resumed = resumed
        .iter()
        .find(|c| c.arguments.first().map(String::as_str) == Some("--resume"))
        .unwrap();
    assert_eq!(resumed.arguments[3..5], ["--name", "revisão de textos"]);
}

#[tokio::test]
async fn coming_back_resumes_each_one_with_its_id_returns_the_seat_and_clears_the_journal() {
    let setup = build(two_sessions_one_seated(), true);
    assert!(run(&setup, GAME).await.0);
    let parked_at = setup.store.load().ok().flatten().map(|p| p.parked_at);
    let before = setup.runner.calls().len();

    let (ok, events) = run(&setup, ModeTarget::Code).await;
    assert!(ok, "{events:?}");
    assert_eq!(
        finished(&events),
        "O Windows voltou ao trabalho: 2 agentes retomados"
    );
    assert!(!setup.store.exists());

    let calls: Vec<Call> = setup.runner.calls().into_iter().skip(before).collect();
    let resumed: Vec<&Call> = calls
        .iter()
        .filter(|c| c.arguments.first().map(String::as_str) == Some("--resume"))
        .collect();
    assert_eq!(resumed.len(), 2);
    assert_eq!(resumed[0].arguments[1], BUILDER);
    assert_eq!(resumed[0].arguments.len(), 4, "{:?}", resumed[0].arguments);
    assert_eq!(resumed[0].arguments[2], "--bg");
    assert_eq!(resumed[1].arguments[..3], ["--resume", REVIEWER, "--bg"]);
    assert_eq!(resumed[1].arguments.len(), 4);
    assert_eq!(
        resumed[0].folder.as_deref(),
        Some(r"C:\Users\dev\code\side-project")
    );
    assert!(resumed[0].arguments.last().is_some_and(|m| {
        m.starts_with("O Windows voltou ao trabalho. O seu assento no canal volta")
    }));
    assert!(
        resumed[1]
            .arguments
            .last()
            .is_some_and(|m| m.ends_with("confira se ficou algo pela metade."))
    );

    let bind: Vec<&Call> = calls
        .iter()
        .filter(|c| c.arguments.contains(&"bind".to_owned()))
        .collect();
    assert_eq!(bind.len(), 1);
    assert_eq!(
        bind[0].env,
        [("KIWI_SEAT_TOKEN".to_owned(), Secret::new(TOKEN))]
    );
    assert!(!bind[0].arguments.iter().any(|a| a.contains(TOKEN)));
    assert_eq!(bind[0].arguments.last().map(String::as_str), Some(BUILDER));
    let resumed_at = calls
        .iter()
        .position(|c| c.arguments.first().map(String::as_str) == Some("--resume"));
    let bound_at = calls
        .iter()
        .position(|c| c.arguments.contains(&"bind".to_owned()));
    assert!(
        resumed_at < bound_at,
        "o assento volta depois do agente: {calls:?}"
    );

    let history = setup.history.load();
    assert_eq!(Some(history[0].started_at), parked_at);
    assert!(history[0].ended_at.is_some());
    assert!(
        history[0]
            .agents
            .iter()
            .all(|a| a.state == ReturnState::Returned)
    );
}

#[tokio::test]
async fn a_journal_written_by_the_mac_bridge_is_resumed_here()
-> Result<(), Box<dyn std::error::Error>> {
    let setup = build(two_sessions_one_seated(), true);
    setup
        .world
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .sessions[0]
        .alive = false;
    let swift = format!(
        r#"{{
  "parkedAt" : "2026-12-16T13:04:05Z",
  "sessions" : [
    {{
      "cwd" : "C:\\Users\\dev\\code\\side-project",
      "name" : "side-project-b1",
      "seat" : {{
        "channel" : "home",
        "handle" : "wren",
        "token" : "{TOKEN}"
      }},
      "sessionID" : "{BUILDER}",
      "shortID" : "4c86d518"
    }}
  ],
  "version" : 1
}}"#
    );
    let parent = setup.store.path().parent().ok_or("sem pasta")?;
    fs::create_dir_all(parent)?;
    fs::write(setup.store.path(), swift)?;
    let (ok, events) = run(&setup, ModeTarget::Code).await;
    assert!(ok, "{events:?}");
    assert!(!setup.store.exists());
    let calls = setup.runner.calls();
    assert!(calls.iter().any(
        |c| c.arguments.first().map(String::as_str) == Some("--resume")
            && c.arguments[1] == BUILDER
    ));
    assert!(
        calls
            .iter()
            .any(|c| c.arguments.contains(&"bind".to_owned())
                && c.env == [("KIWI_SEAT_TOKEN".to_owned(), Secret::new(TOKEN))])
    );
    Ok(())
}

#[tokio::test]
async fn a_busy_session_is_waited_for_and_now_does_not_wait() {
    let mut world = two_sessions_one_seated();
    world.sessions[0].busy_lists = 3;
    let setup = build(world, true);
    let (ok, events) = run(&setup, GAME).await;
    assert!(ok);
    assert_eq!(
        last_state(&events, ModeStep::WaitTurns),
        Some(StepState::Done(None))
    );
    assert!(events.iter().any(|e| matches!(e,
        ModeEvent::Waiting { step: ModeStep::WaitTurns, text }
            if text.starts_with("ainda trabalhando: side-project-b1 · esperando há "))));

    let mut world = two_sessions_one_seated();
    world.sessions[0].busy_lists = 1000;
    let setup = build(world, true);
    let (ok, events) = run(&setup, ModeTarget::Game { now: false }).await;
    assert!(ok);
    assert!(
        matches!(last_state(&events, ModeStep::WaitTurns), Some(StepState::Warning(w)) if w.starts_with("1 ainda trabalhando depois de ") && w.ends_with(": parando assim mesmo"))
    );

    let mut world = two_sessions_one_seated();
    world.sessions[0].busy_lists = 1000;
    let setup = build(world, true);
    let (ok, events) = run(&setup, ModeTarget::Game { now: true }).await;
    assert!(ok);
    assert_eq!(
        last_state(&events, ModeStep::WaitTurns),
        Some(StepState::Skipped(
            "Desligando agora, sem esperar".to_owned()
        ))
    );
}

#[tokio::test]
async fn without_kiwi_or_with_a_refused_seat_the_sessions_still_park_and_it_says_so() {
    let setup = build(two_sessions_one_seated(), false);
    let (ok, events) = run(&setup, GAME).await;
    assert!(ok);
    assert_eq!(
        last_state(&events, ModeStep::HoldSeats),
        Some(StepState::Skipped(NO_KIWI.to_owned()))
    );

    let mut world = two_sessions_one_seated();
    world.hold_fails = true;
    let setup = build(world, true);
    let (ok, events) = run(&setup, GAME).await;
    assert!(ok);
    assert!(
        matches!(last_state(&events, ModeStep::HoldSeats), Some(StepState::Warning(w)) if w.starts_with("@wren: Segurar o assento de @wren saiu com erro 3: assento ocupado"))
    );
    let parked = setup
        .store
        .load()
        .ok()
        .flatten()
        .map(|p| p.sessions)
        .unwrap_or_default();
    assert_eq!(parked.len(), 2);
    assert!(parked.iter().all(|s| s.seat.is_none()));
}

#[tokio::test]
async fn cancelling_after_the_seat_is_held_gives_it_back_and_stops_nothing() {
    let mut world = two_sessions_one_seated();
    let cancel = Arc::new(AtomicBool::new(false));
    world.cancel_on_hold = Some(cancel.clone());
    let setup = build(world, true);
    let (ok, events) = run_with(&setup, GAME, &cancel).await;
    assert!(!ok);
    assert_eq!(finished(&events), "Cancelado: nenhum agente foi parado");
    assert!(events.contains(&ModeEvent::Output {
        step: ModeStep::HoldSeats,
        text: "devolvido: @wren".to_owned()
    }));
    assert!(!setup.store.exists());
    let claude = words(&setup.runner.calls(), CLAUDE);
    assert!(
        !claude
            .iter()
            .any(|w| w.starts_with("stop") || w.starts_with("daemon")),
        "{claude:?}"
    );
    assert!(
        setup
            .runner
            .calls()
            .iter()
            .any(|c| c.arguments.contains(&"bind".to_owned()))
    );
}

#[tokio::test]
async fn a_session_that_does_not_come_back_stays_in_the_journal() {
    let mut world = two_sessions_one_seated();
    world.resume_fails = vec![REVIEWER];
    let setup = build(world, true);
    assert!(run(&setup, GAME).await.0);
    let (ok, events) = run(&setup, ModeTarget::Code).await;
    assert!(!ok);
    assert_eq!(
        finished(&events),
        "1 de 2 retomados; 1 agente não voltou e fica guardado pra tentar de novo"
    );
    let left: Vec<String> = setup
        .store
        .load()
        .ok()
        .flatten()
        .map(|p| p.sessions.into_iter().map(|s| s.session_id).collect())
        .unwrap_or_default();
    assert_eq!(left, [REVIEWER]);
    assert!(
        matches!(last_state(&events, ModeStep::ResumeSessions), Some(StepState::Warning(w)) if w.starts_with("1 de 2 retomados; web-server-rev: "))
    );
}

#[tokio::test]
async fn a_resume_that_exits_well_but_leaves_the_session_failed_does_not_count() {
    let mut world = two_sessions_one_seated();
    world.resume_dies = vec![REVIEWER];
    let setup = build(world, true);
    assert!(run(&setup, GAME).await.0);
    let (ok, events) = run(&setup, ModeTarget::Code).await;
    assert!(!ok);
    assert_eq!(
        finished(&events),
        "1 de 2 retomados; 1 agente não voltou e fica guardado pra tentar de novo"
    );
    assert!(events.iter().any(|event| matches!(event,
        ModeEvent::Output { text, .. }
            if text == "não voltou: web-server-rev: o Claude Code marcou o agente como falha"
    )));
    assert!(
        matches!(last_state(&events, ModeStep::ResumeSessions), Some(StepState::Warning(w)) if w == "1 de 2 retomados; web-server-rev não voltou: o Claude Code marcou o agente como falha")
    );
    let left: Vec<String> = setup
        .store
        .load()
        .ok()
        .flatten()
        .map(|p| p.sessions.into_iter().map(|s| s.session_id).collect())
        .unwrap_or_default();
    assert_eq!(left, [REVIEWER]);
    let history = setup.history.load();
    assert_eq!(
        history[0]
            .agents
            .iter()
            .filter(|a| a.state == ReturnState::Returned)
            .count(),
        1
    );
}

#[tokio::test]
async fn a_copy_of_a_session_that_is_not_running_is_the_one_that_came_back() {
    let setup = build(two_sessions_one_seated(), true);
    assert!(run(&setup, GAME).await.0);
    {
        let mut world = setup.world.lock().unwrap_or_else(PoisonError::into_inner);
        let builder = world.sessions.remove(0);
        world.forgotten.push(builder);
    }
    let before = setup.runner.calls().len();
    let (ok, events) = run(&setup, ModeTarget::Code).await;
    assert!(ok, "{events:?}");
    assert!(events.iter().any(|event| matches!(event,
        ModeEvent::Output { text, .. } if text == "retomado: side-project-b1"
    )));
    let calls: Vec<Call> = setup.runner.calls().into_iter().skip(before).collect();
    assert!(!words(&calls, CLAUDE).iter().any(|w| w.starts_with("stop")));
    let world = setup.world.lock().unwrap_or_else(PoisonError::into_inner);
    assert!(
        world
            .sessions
            .iter()
            .any(|l| l.session_id == COPY && l.alive)
    );
    drop(world);
    let bind: Vec<&Call> = calls
        .iter()
        .filter(|c| c.arguments.contains(&"bind".to_owned()))
        .collect();
    assert_eq!(bind.len(), 1);
    assert_eq!(bind[0].arguments.last().map(String::as_str), Some(COPY));
    assert!(!setup.store.exists());
    assert!(
        setup.history.load()[0]
            .agents
            .iter()
            .all(|a| a.state == ReturnState::Returned)
    );
}

#[tokio::test]
async fn a_copy_opened_on_coming_back_is_stopped_and_counts_as_already_running() {
    let mut world = two_sessions_one_seated();
    world.resume_copies = vec![BUILDER];
    let setup = build(world, true);
    assert!(run(&setup, GAME).await.0);
    let before = setup.runner.calls().len();
    let (ok, events) = run(&setup, ModeTarget::Code).await;
    assert!(ok, "{events:?}");
    assert!(events.iter().any(|event| matches!(event,
        ModeEvent::Output { text, .. }
            if text == "já estava rodando: side-project-b1 (a cópia c9f0f45b foi parada)"
    )));
    let calls: Vec<Call> = setup.runner.calls().into_iter().skip(before).collect();
    assert!(words(&calls, CLAUDE).contains(&"stop c9f0f45b".to_owned()));
    let world = setup.world.lock().unwrap_or_else(PoisonError::into_inner);
    assert!(
        world
            .sessions
            .iter()
            .any(|l| l.session_id == COPY && !l.alive)
    );
    drop(world);
    let bind: Vec<&Call> = calls
        .iter()
        .filter(|c| c.arguments.contains(&"bind".to_owned()))
        .collect();
    assert_eq!(bind.len(), 1);
    assert_eq!(bind[0].arguments.last().map(String::as_str), Some(BUILDER));
    assert!(!setup.store.exists());
}

#[tokio::test]
async fn a_broken_journal_resumes_nothing_and_is_kept() -> Result<(), Box<dyn std::error::Error>> {
    let setup = build(two_sessions_one_seated(), true);
    let parent = setup.store.path().parent().ok_or("sem pasta")?;
    fs::create_dir_all(parent)?;
    fs::write(setup.store.path(), "{")?;
    let (ok, events) = run(&setup, ModeTarget::Code).await;
    assert!(!ok);
    assert!(finished(&events).starts_with("Não consegui ler o diário de quem está estacionado"));
    assert_eq!(fs::read_to_string(setup.store.path())?, "{");
    assert!(setup.runner.calls().is_empty());
    let (ok, _) = run(&setup, GAME).await;
    assert!(!ok);
    assert_eq!(fs::read_to_string(setup.store.path())?, "{");
    assert!(
        !words(&setup.runner.calls(), CLAUDE)
            .iter()
            .any(|w| w.starts_with("stop"))
    );
    Ok(())
}

#[tokio::test]
async fn with_nothing_parked_coming_back_only_closes_the_history() {
    let setup = build(two_sessions_one_seated(), true);
    let (ok, events) = run(&setup, ModeTarget::Code).await;
    assert!(ok);
    assert_eq!(finished(&events), "O Windows voltou ao trabalho");
    assert_eq!(
        last_state(&events, ModeStep::ResumeSessions),
        Some(StepState::Skipped(
            "Nenhum agente estava estacionado".to_owned()
        ))
    );
    assert!(setup.runner.calls().is_empty());
}

#[tokio::test]
async fn freeing_twice_keeps_the_first_park_and_adds_nothing_twice() {
    let setup = build(two_sessions_one_seated(), true);
    assert!(run(&setup, GAME).await.0);
    let first = setup.store.load().ok().flatten();
    let (ok, _) = run(&setup, GAME).await;
    assert!(ok);
    let second = setup.store.load().ok().flatten();
    assert_eq!(
        first.as_ref().map(|p| p.parked_at),
        second.as_ref().map(|p| p.parked_at)
    );
    assert_eq!(second.map(|p| p.sessions.len()), Some(2));
}

#[test]
fn the_screen_gets_each_event_as_plain_json() -> Result<(), serde_json::Error> {
    let shown = |event: ModeEvent| serde_json::to_string(&event);
    assert_eq!(
        shown(ModeEvent::Plan {
            steps: vec![ModeStep::ResumeSessions, ModeStep::ReleaseSeats]
        })?,
        r#"{"kind":"plan","steps":["resumeSessions","releaseSeats"]}"#
    );
    assert_eq!(
        shown(ModeEvent::Step {
            step: ModeStep::WaitTurns,
            state: StepState::Done(None)
        })?,
        r#"{"kind":"step","step":"waitTurns","state":{"is":"done","text":null}}"#
    );
    assert_eq!(
        shown(ModeEvent::Step {
            step: ModeStep::HoldSeats,
            state: StepState::Running
        })?,
        r#"{"kind":"step","step":"holdSeats","state":{"is":"running"}}"#
    );
    assert_eq!(
        shown(ModeEvent::Finished {
            ok: true,
            message: "O Windows voltou ao trabalho".to_owned()
        })?,
        r#"{"kind":"finished","ok":true,"message":"O Windows voltou ao trabalho"}"#
    );
    Ok(())
}

#[tokio::test]
async fn the_screen_knows_when_the_windows_is_free() {
    let setup = build(two_sessions_one_seated(), true);
    assert_eq!(
        setup.mode.mode(),
        WindowsMode {
            free: false,
            parked: 0,
            problem: None,
            turn_wait_minutes: 0
        }
    );
    assert!(run(&setup, GAME).await.0);
    assert_eq!(
        setup.mode.mode(),
        WindowsMode {
            free: true,
            parked: 2,
            problem: None,
            turn_wait_minutes: 0
        }
    );
    assert!(run(&setup, ModeTarget::Code).await.0);
    assert_eq!(
        setup.mode.mode(),
        WindowsMode {
            free: false,
            parked: 0,
            problem: None,
            turn_wait_minutes: 0
        }
    );
}

#[test]
fn the_screen_asks_with_three_words_only() {
    assert_eq!(ModeTarget::parse("code"), Some(ModeTarget::Code));
    assert_eq!(
        ModeTarget::parse("free"),
        Some(ModeTarget::Game { now: false })
    );
    assert_eq!(
        ModeTarget::parse("freeNow"),
        Some(ModeTarget::Game { now: true })
    );
    assert_eq!(ModeTarget::parse("game"), None);
}

#[test]
fn the_wait_the_screen_promises_is_the_one_the_core_waits() {
    assert_eq!(ModeTiming::default().turn_wait_minutes(), 3);
    let seconds = |s| ModeTiming {
        turn_wait: Duration::from_secs(s),
        poll_every: Duration::from_secs(1),
    };
    assert_eq!(seconds(60).turn_wait_minutes(), 1);
    assert_eq!(seconds(61).turn_wait_minutes(), 2);
}

fn waits(events: &[ModeEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|event| match event {
            ModeEvent::Waiting {
                step: ModeStep::WaitTurns,
                text,
            } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn ten_rounds_of_the_same_wait_are_one_line_that_is_replaced() {
    let mut world = two_sessions_one_seated();
    world.sessions[0].busy_lists = 10;
    let setup = build(world, true);
    let (ok, events) = run(&setup, GAME).await;
    assert!(ok);
    let waits = waits(&events);
    assert_eq!(waits.len(), 9, "{events:?}");
    assert!(
        waits
            .iter()
            .all(|text| text.starts_with("ainda trabalhando: side-project-b1 · esperando há ")),
        "{waits:?}"
    );
    assert!(
        !events.iter().any(|event| matches!(
            event,
            ModeEvent::Output {
                step: ModeStep::WaitTurns,
                ..
            }
        )),
        "a wait never adds a line: {events:?}"
    );
}

#[tokio::test]
async fn the_wait_line_changes_when_who_is_working_changes() {
    let mut world = two_sessions_one_seated();
    world.sessions[0].busy_lists = 6;
    world.sessions[1].alive = true;
    world.sessions[1].busy_lists = 3;
    let setup = build(world, true);
    let (ok, events) = run(&setup, GAME).await;
    assert!(ok);
    let names: Vec<String> = waits(&events)
        .iter()
        .filter_map(|text| text.split(" · ").next().map(str::to_owned))
        .collect();
    assert!(
        names.first().is_some_and(|first| first.contains(", ")),
        "{names:?}"
    );
    assert_eq!(
        names.last().map(String::as_str),
        Some("ainda trabalhando: side-project-b1"),
        "{names:?}"
    );
}

#[test]
fn the_wait_says_how_long_in_seconds_then_minutes() {
    use super::{still_working, waited_words};
    assert_eq!(waited_words(Duration::from_secs(0)), "0 s");
    assert_eq!(waited_words(Duration::from_secs(45)), "45 s");
    assert_eq!(waited_words(Duration::from_secs(60)), "1 min");
    assert_eq!(waited_words(Duration::from_secs(90)), "1 min 30 s");
    assert_eq!(
        still_working(&["b1", "b2"], Duration::from_secs(125)),
        "ainda trabalhando: b1, b2 · esperando há 2 min 5 s"
    );
}

mod day_end;
