use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use super::{
    GameMode, ModeEvent, ModeStep, ModeTarget, ModeTiming, OldSeats, StepState, TurnsRule,
    WindowsMode,
};
use crate::claude::ClaudeHost;
use crate::command::{CommandResult, Secret};
use crate::computer::Computer;
use crate::fake::{Call, FakeRunner};
use crate::history::{HistoryStore, ReturnState};
use crate::parked::{ParkedSession, ParkedSessions, ParkedStore};
use crate::presets::PresetStore;
use crate::sessions::{Left, Sessions, SessionsConfig};
use crate::stamp::Stamp;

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
    falling: bool,
    left: Option<&'static str>,
    busy_lists: usize,
    flags: &'static [&'static str],
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Waker {
    #[default]
    Nobody,
    OnceAfter(usize),
    Always,
}

#[derive(Default)]
struct World {
    sessions: Vec<Live>,
    resume_fails: Vec<&'static str>,
    resume_dies: Vec<&'static str>,
    resume_copies: Vec<&'static str>,
    forgotten: Vec<Live>,
    another_wakes: Waker,
    calls: usize,
    refuses_removal: bool,
    list_dies_after_stopping: bool,
    forgotten_come_back_as_copies: bool,
    lists: usize,
    lists_that_fail: std::ops::Range<usize>,
    joins_at: Option<(usize, Live)>,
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
            falling: false,
            left: None,
            busy_lists: 0,
            flags: &["--name", "x", "--model", "haiku"],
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
            falling: false,
            left: None,
            busy_lists: 0,
            flags: &["--name", "x", "--model", "haiku"],
        }
    }

    fn another_program_wakes_who_sleeps(&mut self) {
        self.calls += 1;
        let wakes = match self.another_wakes {
            Waker::Nobody => false,
            Waker::OnceAfter(call) => call == self.calls,
            Waker::Always => true,
        };
        if wakes {
            self.sessions.iter_mut().for_each(|live| live.alive = true);
        }
    }

    fn list(&mut self) -> CommandResult {
        self.lists += 1;
        if let Some((_, late)) = self.joins_at.take_if(|(at, _)| *at == self.lists) {
            self.sessions.push(late);
        }
        if self.lists_that_fail.contains(&self.lists) {
            return CommandResult::failure(1, "supervisor did not respond");
        }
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
                        r#"{{"id":"{}","cwd":"{cwd}","kind":"background","startedAt":1797261269617,"sessionId":"{}","name":"{}","state":"{}"}}"#,
                        live.short_id,
                        live.session_id,
                        live.name,
                        if live.falling { "blocked" } else { "done" }
                    )
                }
            })
            .collect();
        CommandResult::success(format!("[{}]", entries.join(",")))
    }

    fn claude(&mut self, arguments: &[String]) -> CommandResult {
        let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
        match words.as_slice() {
            ["agents", "--json", "--all"]
                if self.list_dies_after_stopping && self.sessions.iter().all(|l| !l.alive) =>
            {
                CommandResult::failure(1, "supervisor did not respond")
            }
            ["agents", "--json", "--all"] => self.list(),
            ["stop", short] => {
                for live in &mut self.sessions {
                    if live.short_id == *short {
                        live.alive = false;
                    }
                }
                CommandResult::success("stopped\n")
            }
            ["rm", _] if self.refuses_removal => CommandResult::failure(1, "não deu"),
            ["rm", short] => {
                let Some(at) = self.sessions.iter().position(|l| l.short_id == *short) else {
                    return CommandResult::failure(1, "não está na lista");
                };
                let mut gone = self.sessions.remove(at);
                gone.alive = false;
                self.forgotten.push(gone);
                CommandResult::success("removed\n")
            }
            ["daemon", "stop", "--any"] => CommandResult::success(""),
            ["--resume", id, "--bg", ..] => {
                if self.resume_fails.contains(id) {
                    return CommandResult::failure(1, "não deu");
                }
                let at = self.forgotten.iter().position(|l| l.session_id == *id);
                if let Some(at) = at.filter(|_| !self.forgotten_come_back_as_copies) {
                    let back = self.forgotten.remove(at);
                    self.sessions.push(back);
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
                live.alive = !dies;
                live.failed = dies;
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
            let answer = world.claude(&call.arguments);
            world.another_program_wakes_who_sleeps();
            answer
        } else if call.executable == KIWI {
            world.kiwi(&call.arguments)
        } else {
            CommandResult::failure(1, "programa desconhecido")
        }
    }));
    let folder = Folder::new();
    let home = folder.0.join("home");
    for live in &world
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .sessions
    {
        let job = home.join(".claude").join("jobs").join(live.short_id);
        fs::create_dir_all(&job).unwrap();
        let mut state =
            serde_json::json!({ "respawnFlags": live.flags, "providerEnv": {"KEY": "never-read"} });
        if let Some(left) = live.left {
            let left: serde_json::Map<String, serde_json::Value> =
                serde_json::from_str(left).unwrap();
            state.as_object_mut().unwrap().extend(left);
        }
        fs::write(job.join("state.json"), state.to_string()).unwrap();
    }
    let mut host =
        ClaudeHost::new(Computer::Windows, Some(CLAUDE.to_owned())).with_folder_check(|_| true);
    host.home = home.to_str().map(str::to_owned);
    let sessions = Sessions::new(host, runner.clone()).with_config(SessionsConfig {
        settles_within: Duration::from_millis(300),
        came_back_wait: Duration::from_millis(10),
        ..SessionsConfig::default()
    });
    let seats = OldSeats::new(runner.clone(), kiwi.then(|| KIWI.to_owned()));
    let store = ParkedStore::windows_in(&folder.0);
    let history = HistoryStore::in_data_dir(&folder.0);
    let mode = GameMode::new(
        sessions,
        seats,
        PresetStore::new(folder.0.join("presets.json")),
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

fn two_sessions() -> World {
    World {
        sessions: vec![World::builder_working(), World::reviewer_asleep()],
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

const GAME: ModeTarget = ModeTarget::Game(TurnsRule::Wait);

#[tokio::test]
async fn freeing_parks_every_open_session_stops_what_runs_and_takes_all_off_the_list() {
    let setup = build(two_sessions(), true);
    let (ok, events) = run(&setup, GAME).await;
    assert!(ok, "{events:?}");
    assert_eq!(
        finished(&events),
        "O Windows está livre · 2 agentes guardados"
    );
    assert_eq!(
        events.first(),
        Some(&ModeEvent::Plan {
            steps: ModeStep::plan(&GAME)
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
    for session in &parked.sessions {
        assert_eq!(session.seat, None);
        assert_eq!(
            session.options.as_deref(),
            Some(&["--model".to_owned(), "haiku".to_owned()][..])
        );
    }

    let calls = setup.runner.calls();
    let claude = words(&calls, CLAUDE);
    assert!(claude.contains(&"stop 4c86d518".to_owned()), "{claude:?}");
    assert!(!claude.contains(&"stop 9e0f1a2b".to_owned()), "{claude:?}");
    assert!(
        claude.contains(&"daemon stop --any".to_owned()),
        "{claude:?}"
    );
    for id in ["4c86d518", "9e0f1a2b"] {
        assert!(claude.contains(&format!("rm {id}")), "{claude:?}");
    }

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
async fn coming_back_resumes_each_one_with_its_id_and_clears_the_journal() {
    let setup = build(two_sessions(), true);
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
    assert_eq!(resumed[0].arguments.len(), 8, "{:?}", resumed[0].arguments);
    assert_eq!(resumed[0].arguments[2], "--bg");
    assert_eq!(resumed[1].arguments[..3], ["--resume", REVIEWER, "--bg"]);
    assert_eq!(resumed[1].arguments.len(), 8);
    assert_eq!(
        resumed[0].folder.as_deref(),
        Some(r"C:\Users\dev\code\side-project")
    );
    for call in resumed {
        assert!(
            call.arguments
                .last()
                .is_some_and(|m| m.ends_with("confira se ficou algo pela metade."))
        );
    }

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
    let setup = build(two_sessions(), true);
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
    let mut world = two_sessions();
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

    let mut world = two_sessions();
    world.sessions[0].busy_lists = 1000;
    let setup = build(world, true);
    let (ok, events) = run(&setup, ModeTarget::Game(TurnsRule::Wait)).await;
    assert!(!ok);
    assert_eq!(
        last_state(&events, ModeStep::WaitTurns),
        Some(StepState::Skipped("Ninguém foi parado".to_owned()))
    );

    let mut world = two_sessions();
    world.sessions[0].busy_lists = 1000;
    let setup = build(world, true);
    let (ok, events) = run(&setup, ModeTarget::Game(TurnsRule::Now)).await;
    assert!(ok);
    assert_eq!(
        last_state(&events, ModeStep::WaitTurns),
        Some(StepState::Skipped(
            "Desligando agora, sem esperar".to_owned()
        ))
    );
}

#[tokio::test]
async fn cancelling_before_the_stop_leaves_everyone_as_they_were() {
    let setup = build(two_sessions(), true);
    let (ok, events) = run_with(&setup, GAME, &AtomicBool::new(true)).await;
    assert!(!ok);
    assert_eq!(finished(&events), "Cancelado: nenhum agente foi parado");
    assert!(!setup.store.exists());
    let claude = words(&setup.runner.calls(), CLAUDE);
    assert!(claude.iter().all(|w| w.starts_with("agents")), "{claude:?}");
}

#[tokio::test]
async fn a_session_that_does_not_come_back_stays_in_the_journal() {
    let mut world = two_sessions();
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
    let mut world = two_sessions();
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

fn fell(session_id: &'static str, name: &'static str, left: Option<&'static str>) -> Live {
    Live {
        session_id,
        short_id: &session_id[..8],
        name,
        alive: false,
        failed: true,
        left,
        ..World::builder_working()
    }
}

#[tokio::test]
async fn turning_everyone_back_on_right_after_the_fall_waits_once_for_all() {
    const SECOND: &str = "3c2b1a0f-4d3c-4e5f-8a6b-7c8d9e0f1a2b";
    const THIRD: &str = "5d4c3b2a-4d3c-4e5f-8a6b-7c8d9e0f1a2b";
    let names = [(BUILDER, "b1"), (SECOND, "b2"), (THIRD, "b3")];
    let falling = names.map(|(id, name)| Live {
        failed: false,
        falling: true,
        ..fell(id, name, None)
    });
    let world = World {
        sessions: falling.to_vec(),
        ..World::default()
    };
    let setup = build(world, true);
    setup.store.save(&parked_as(&names)).unwrap();
    run(&setup, ModeTarget::Code).await;

    let calls = setup.runner.calls();
    let claude = calls.iter().filter(|call| call.executable == CLAUDE);
    let resumed: Vec<usize> = claude
        .enumerate()
        .filter(|(_, call)| call.arguments[0] == "--resume")
        .map(|(at, _)| at)
        .collect();
    assert_eq!(resumed.len(), 3);
    assert!(resumed[0] > 3, "{resumed:?}");
    assert!(resumed[2] - resumed[0] <= 6, "{resumed:?}");
}

#[tokio::test]
async fn who_was_parked_while_asking_comes_back_without_a_word() {
    const ASKED: &str = "5d4c3b2a-4d3c-4e5f-8a6b-7c8d9e0f1a2b";
    let asking = Live {
        session_id: ASKED,
        short_id: &ASKED[..8],
        name: "b2",
        left: Some(r#"{"state":"working","tempo":"blocked","needs":"answer: Qual?"}"#),
        ..World::builder_working()
    };
    let world = World {
        sessions: vec![World::builder_working(), asking],
        ..World::default()
    };
    let setup = build(world, true);
    assert!(run(&setup, GAME).await.0);
    let parked = setup.store.load().unwrap().unwrap().sessions;
    let left: Vec<Option<Left>> = parked.iter().map(|one| one.left).collect();
    assert_eq!(left, [Some(Left::Going), Some(Left::Asking)]);

    let (_, events) = run(&setup, ModeTarget::Code).await;
    let Some(StepState::Warning(said)) = last_state(&events, ModeStep::ResumeSessions) else {
        panic!("{events:?}")
    };
    assert!(said.contains("O agente b2 voltou a rodar, mas o Claude Code não repete a pergunta."));
    let calls = setup.runner.calls();
    let spoken: Vec<bool> = calls
        .iter()
        .filter(|call| {
            call.arguments
                .first()
                .is_some_and(|word| word == "--resume")
        })
        .map(|call| {
            call.arguments
                .last()
                .is_some_and(|word| word.contains(super::resume_opening()))
        })
        .collect();
    assert_eq!(spoken, [true, false]);
}

fn parked_as(agents: &[(&str, &str)]) -> ParkedSessions {
    let parked = agents.iter().map(|(id, name)| ParkedSession {
        session_id: (*id).to_owned(),
        short_id: None,
        name: Some((*name).to_owned()),
        cwd: r"C:\Users\dev\code\side-project".to_owned(),
        seat: None,
        options: None,
        left: None,
    });
    ParkedSessions::new(Stamp::now(), parked.collect())
}

#[tokio::test]
async fn after_a_crash_everyone_parked_comes_back_and_only_who_may_have_asked_needs_the_person() {
    const GONE: &str = "3c2b1a0f-4d3c-4e5f-8a6b-7c8d9e0f1a2b";
    const ASKED: &str = "5d4c3b2a-4d3c-4e5f-8a6b-7c8d9e0f1a2b";
    const BROKEN: &str = "7e6d5c4b-4d3c-4e5f-8a6b-7c8d9e0f1a2b";
    let asking = r#"{"state":"working","tempo":"blocked","needs":"approve Read: a.txt"}"#;
    let busy = r#"{"state":"working","tempo":"active"}"#;
    let world = World {
        sessions: vec![
            fell(BUILDER, "b1", Some(busy)),
            fell(GONE, "b2", Some(busy)),
            fell(ASKED, "b3", Some(asking)),
            fell(BROKEN, "b4", None),
        ],
        resume_fails: vec![GONE],
        ..World::default()
    };
    let setup = build(world, true);
    let parked = [(BUILDER, "b1"), (GONE, "b2"), (ASKED, "b3"), (BROKEN, "b4")];
    setup.store.save(&parked_as(&parked)).unwrap();

    let (ok, events) = run(&setup, ModeTarget::Code).await;
    assert!(!ok);
    let Some(StepState::Warning(said)) = last_state(&events, ModeStep::ResumeSessions) else {
        panic!("{events:?}")
    };
    assert!(said.starts_with("3 de 4 retomados"), "{said}");
    for (agent, times) in [("b1", 0), ("b2", 1), ("b3", 1), ("b4", 1)] {
        assert_eq!(said.matches(agent).count(), times, "{agent}: {said}");
    }
    assert!(said.contains("O agente b3 voltou a rodar, mas o Claude Code não repete a pergunta."));
    assert!(
        said.contains("O agente b4 voltou a rodar. Não deu pra saber se ele tinha uma pergunta")
    );

    let resumes: Vec<Vec<String>> = setup
        .runner
        .calls()
        .into_iter()
        .map(|call| call.arguments)
        .filter(|words| words[0] == "--resume")
        .collect();
    let spoken: Vec<(&str, usize)> = resumes
        .iter()
        .map(|words| (words[1].as_str(), words.len()))
        .collect();
    assert_eq!(spoken, [(BUILDER, 4), (GONE, 4), (ASKED, 3), (BROKEN, 3)]);
    let world = setup.world.lock().unwrap();
    assert_eq!(world.sessions.len(), 4);
    assert_eq!(world.sessions.iter().filter(|one| one.alive).count(), 3);
    let left = setup.store.load().unwrap().unwrap().sessions;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].session_id, GONE);
}

#[tokio::test]
async fn a_copy_of_a_session_that_is_not_running_is_the_one_that_came_back() {
    let world = World {
        forgotten_come_back_as_copies: true,
        ..two_sessions()
    };
    let setup = build(world, true);
    assert!(run(&setup, GAME).await.0);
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
    let mut world = two_sessions();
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
    assert!(!setup.store.exists());
}

#[tokio::test]
async fn a_broken_journal_resumes_nothing_and_is_kept() -> Result<(), Box<dyn std::error::Error>> {
    let setup = build(two_sessions(), true);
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
    let setup = build(two_sessions(), true);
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
    let setup = build(two_sessions(), true);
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
            steps: vec![ModeStep::ListSessions, ModeStep::WaitTurns]
        })?,
        r#"{"kind":"plan","steps":["listSessions","waitTurns"]}"#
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
            step: ModeStep::StopSessions,
            state: StepState::Running
        })?,
        r#"{"kind":"step","step":"stopSessions","state":{"is":"running"}}"#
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
    let setup = build(two_sessions(), true);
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
fn the_screen_asks_with_four_words_only() {
    assert_eq!(
        ModeTarget::parse("code", Vec::new()),
        Some(ModeTarget::Code)
    );
    assert_eq!(
        ModeTarget::parse("free", Vec::new()),
        Some(ModeTarget::Game(TurnsRule::Wait))
    );
    assert_eq!(
        ModeTarget::parse("freeNow", Vec::new()),
        Some(ModeTarget::Game(TurnsRule::Now))
    );
    assert_eq!(ModeTarget::parse("game", Vec::new()), None);
    let knowing = vec![BUILDER.to_owned()];
    assert_eq!(
        ModeTarget::parse("stopAnyway", knowing.clone()),
        Some(ModeTarget::Game(TurnsRule::StopAnyway { knowing }))
    );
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
    let mut world = two_sessions();
    world.sessions[0].busy_lists = 10;
    let setup = build(world, true);
    let (ok, events) = run(&setup, GAME).await;
    assert!(ok);
    let waits = waits(&events);
    assert_eq!(waits.len(), 10, "{events:?}");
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
    let mut world = two_sessions();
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
mod still_working;

fn awake(setup: &Setup) -> Vec<&'static str> {
    let world = setup.world.lock().unwrap_or_else(PoisonError::into_inner);
    let sessions = world.sessions.iter().filter(|live| live.alive);
    sessions.map(|live| live.name).collect()
}

#[tokio::test]
async fn nobody_is_awake_after_freeing_whenever_another_program_wakes_them() {
    let quiet = build(two_sessions(), false);
    assert!(run(&quiet, GAME).await.0);
    let calls = words(&quiet.runner.calls(), CLAUDE).len();
    for call in 1..=calls {
        let world = World {
            another_wakes: Waker::OnceAfter(call),
            ..two_sessions()
        };
        let setup = build(world, false);
        let (ok, events) = run(&setup, GAME).await;
        assert!(ok, "acordou depois da chamada {call}: {events:?}");
        assert_eq!(awake(&setup), Vec::<&str>::new(), "chamada {call}");
        let (ok, events) = run(&setup, ModeTarget::Code).await;
        assert!(ok, "{events:?}");
        assert_eq!(awake(&setup).len(), 2, "chamada {call}");
    }
}

#[tokio::test]
async fn whoever_has_unknown_options_or_a_worktree_stays_listed_and_is_named() {
    let mut reviewer = World::reviewer_asleep();
    reviewer.flags = &["--add-dir", "/x"];
    let mut builder = World::builder_working();
    builder.cwd = r"C:\Users\dev\code\app\.claude\worktrees\b1";
    let setup = build(
        World {
            sessions: vec![builder, reviewer],
            ..World::default()
        },
        false,
    );
    let (ok, events) = run(&setup, GAME).await;
    assert!(ok, "{events:?}");
    let claude = words(&setup.runner.calls(), CLAUDE);
    assert!(!claude.iter().any(|w| w.starts_with("rm")), "{claude:?}");
    assert!(claude.contains(&"stop 4c86d518".to_owned()), "{claude:?}");
    assert_eq!(
        last_state(&events, ModeStep::StopSessions),
        Some(StepState::Warning(
            "side-project-b1, web-server-rev na lista do Claude: outro programa ainda pode acordar"
                .to_owned()
        ))
    );
}

#[tokio::test]
async fn whoever_stays_listed_is_stopped_again_when_another_program_wakes_them() {
    let world = |another_wakes| {
        let mut builder = World::builder_working();
        builder.flags = &["--add-dir", "/x"];
        World {
            sessions: vec![builder],
            another_wakes,
            ..World::default()
        }
    };
    let stops = |setup: &Setup| {
        let claude = words(&setup.runner.calls(), CLAUDE);
        let at = claude.iter().enumerate();
        at.filter(|(_, line)| *line == "stop 4c86d518")
            .map(|(at, _)| at + 1)
            .collect::<Vec<_>>()
    };
    let quiet = build(world(Waker::Nobody), false);
    assert!(run(&quiet, GAME).await.0);
    let setup = build(world(Waker::OnceAfter(stops(&quiet)[0])), false);
    let (ok, events) = run(&setup, GAME).await;
    assert!(ok, "devia ter parado de novo: {events:?}");
    assert_eq!(stops(&setup).len(), 2);
    assert_eq!(awake(&setup), Vec::<&str>::new());
}

#[tokio::test]
async fn a_windows_where_someone_keeps_waking_is_not_called_free() {
    let setup = build(
        World {
            another_wakes: Waker::Always,
            refuses_removal: true,
            ..two_sessions()
        },
        false,
    );
    let (ok, events) = run(&setup, GAME).await;
    assert!(!ok);
    assert_eq!(
        finished(&events),
        "O Windows não ficou livre: outro programa voltou a ligar side-project-b1, web-server-rev"
    );
    let parked = setup.store.load().unwrap().unwrap();
    assert_eq!(parked.sessions.len(), 2);
}

#[tokio::test]
async fn whoever_left_the_list_comes_back_with_the_same_options() {
    let setup = build(two_sessions(), false);
    assert!(run(&setup, GAME).await.0);
    let text = fs::read_to_string(setup.store.path()).unwrap();
    assert!(!text.contains("never-read"), "{text}");
    assert!(run(&setup, ModeTarget::Code).await.0);
    let claude = words(&setup.runner.calls(), CLAUDE);
    let resumed: Vec<&String> = claude
        .iter()
        .filter(|w| w.starts_with("--resume"))
        .collect();
    assert_eq!(resumed.len(), 2);
    for line in resumed {
        assert!(line.contains("--model haiku"), "{line}");
    }
}

#[tokio::test]
async fn freeing_again_reads_the_options_of_who_is_back_on_the_list() {
    for (state, kept) in [
        (
            r#"{"respawnFlags":["--model","opus"]}"#,
            Some(vec!["--model".to_owned(), "opus".to_owned()]),
        ),
        (r#"{"respawnFlags":["--add-dir","/x"]}"#, None),
        ("{}", None),
    ] {
        let setup = build(two_sessions(), false);
        assert!(run(&setup, GAME).await.0);
        setup.world.lock().unwrap().sessions = vec![World::builder_working()];
        let job = setup._folder.0.join("home/.claude/jobs/4c86d518");
        fs::create_dir_all(&job).unwrap();
        fs::write(job.join("state.json"), state).unwrap();
        run(&setup, GAME).await;
        let parked = setup.store.load().unwrap().unwrap().sessions;
        assert_eq!(parked.len(), 2);
        assert_eq!(parked[0].options, kept);
        assert!(parked[1].options.is_some());
        let removed = words(&setup.runner.calls(), CLAUDE);
        let removed = removed.iter().filter(|w| *w == "rm 4c86d518").count();
        assert_eq!(removed, if kept.is_some() { 2 } else { 1 });
    }
}

#[tokio::test]
async fn an_old_journal_says_who_came_back_without_its_options() {
    let setup = build(two_sessions(), false);
    assert!(run(&setup, GAME).await.0);
    let mut parked = setup.store.load().unwrap().unwrap();
    parked.sessions[0].options = None;
    setup.store.save(&parked).unwrap();
    let (ok, events) = run(&setup, ModeTarget::Code).await;
    assert!(ok, "{events:?}");
    assert_eq!(
        last_state(&events, ModeStep::ResumeSessions),
        Some(StepState::Warning(
            "2 de 2 retomados; side-project-b1 voltou sem as opções dele: confira o modelo e as permissões"
                .to_owned()
        ))
    );
}

#[tokio::test]
async fn a_list_that_dies_after_the_stop_is_not_read_as_everyone_asleep() {
    let setup = build(
        World {
            list_dies_after_stopping: true,
            ..two_sessions()
        },
        false,
    );
    let (ok, events) = run(&setup, GAME).await;
    assert!(!ok);
    assert!(
        finished(&events).starts_with("Parei os agentes, mas não consegui conferir"),
        "{events:?}"
    );
    assert_eq!(setup.store.load().unwrap().unwrap().sessions.len(), 2);
}
