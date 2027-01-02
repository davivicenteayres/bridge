use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};

use bridge_core::sessions::SessionsConfig;
use bridge_core::{
    Call, ClaudeHost, CommandResult, Computer, FakeRunner, ParkedError, ParkedSession,
    ParkedSessions, Stamp,
};

use super::waiting::{Ending, LONGEST_WAIT, MOST_WAITING};
use super::*;

const MAC: MachineId = MachineId::new([1; 32]);
const OTHER: MachineId = MachineId::new([2; 32]);
const WORKING: &str = "4c86d518-b982-4015-a022-6f47f914e501";
const ASLEEP: &str = "4c86d518-b982-4015-a022-6f47f914e502";
const IN_TERMINAL: &str = "4c86d518-b982-4015-a022-6f47f914e503";
const LIST: &str = r#"[
 {"pid":4242,"id":"aa11bb22","cwd":"/Users/dev/code/side-project","kind":"background","startedAt":3,"sessionId":"4c86d518-b982-4015-a022-6f47f914e501","name":"side-project-b1","state":"working"},
 {"id":"aa11bb23","cwd":"/Users/dev/code/side-project","kind":"background","startedAt":2,"sessionId":"4c86d518-b982-4015-a022-6f47f914e502","name":"side-project-b2","state":"done"},
 {"pid":4243,"cwd":"/Users/dev/code/side-project","kind":"interactive","startedAt":1,"sessionId":"4c86d518-b982-4015-a022-6f47f914e503","name":"side-project-b3"}
]"#;

pub(crate) struct Place(PathBuf);

impl Place {
    fn new() -> Self {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("bridge-host-hands-{}-{number}", std::process::id());
        let place = Self(std::env::temp_dir().join(name));
        fs::create_dir_all(place.0.join("KiwiBridge")).unwrap();
        fs::create_dir_all(place.project()).unwrap();
        place
    }

    fn project(&self) -> PathBuf {
        self.0.join("home").join("side-project")
    }

    fn write(&self, file: &str, text: &str) {
        fs::write(self.0.join("KiwiBridge").join(file), text).unwrap();
    }

    pub(crate) fn with_choices(&self) {
        let presets: Vec<String> = [("docs", true), ("fechado", false)]
            .iter()
            .map(|(id, open)| {
                format!(
                    r#"{{"builtIn":false,"contextWindow":200000,"effort":"medium","extraInstructions":"","id":"{id}","model":"claude-opus-5-6","name":"Docs","openFromOthers":{open},"openFromOutside":true,"program":"claude","shortcut":"doc","skipPermissions":false,"tools":"full"}}"#
                )
            })
            .collect();
        self.write(
            "presets.json",
            &format!(r#"{{"presets":[{}],"version":1}}"#, presets.join(",")),
        );
        let project = self.project();
        let gone = self.0.join("gone");
        let projects = serde_json::json!({
            "side-project": project, "sumiu": gone, "tudo": self.0.join("home"),
        });
        self.write("project-folders.json", &projects.to_string());
        let used = serde_json::json!({ "mac": [self.0], "windows": [self.0] });
        self.write("opened-folders.json", &used.to_string());
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn shelf(place: &Place) -> Shelf {
    let home = place.0.join("home").to_string_lossy().into_owned();
    Shelf::new(&place.0, Computer::current(), Some(home))
}

fn looking_once(sessions: Sessions) -> Sessions {
    sessions.with_config(SessionsConfig {
        seen_within: std::time::Duration::ZERO,
        ..SessionsConfig::default()
    })
}

struct Desk {
    runner: Arc<FakeRunner>,
    hands: CoreHands,
    place: Place,
}

impl Desk {
    fn new(list: &'static str, stops: bool, parked: Parked) -> Self {
        let asleep = AtomicBool::new(false);
        let runner = Arc::new(FakeRunner::new(move |call: &Call| {
            let has = |word: &str| call.arguments.iter().any(|argument| argument == word);
            if has("agents") {
                CommandResult::success(if asleep.load(Ordering::Relaxed) {
                    list.replace(r#""pid":4242,"#, "")
                } else {
                    list.to_owned()
                })
            } else if has("stop") && !stops {
                CommandResult::failure(1, "/Users/dev/segredo não deu")
            } else if has("--bg") {
                CommandResult::success("backgrounded · aa11bb99 · doc-1\n")
            } else {
                asleep.fetch_or(has("stop"), Ordering::Relaxed);
                CommandResult::success("")
            }
        }));
        let host = ClaudeHost::new(Computer::current(), Some("/opt/claude".to_owned()));
        let sessions = looking_once(Sessions::new(host, runner.clone()));
        let place = Place::new();
        let hands = CoreHands::new(sessions, parked, shelf(&place));
        Self {
            runner,
            hands,
            place,
        }
    }

    fn usual() -> Self {
        Self::new(LIST, true, Box::new(|| Ok(None)))
    }

    async fn stop(&self, agent: &str) -> Outcome {
        let data = serde_json::to_string(&Which {
            agent: agent.to_owned(),
        })
        .unwrap();
        self.hands.act(MAC, Action::Stop, &data, &|| true).await
    }

    fn stopped(&self) -> usize {
        let calls = self.runner.calls();
        calls
            .iter()
            .filter(|call| call.arguments.iter().any(|word| word == "stop"))
            .count()
    }
}

#[tokio::test]
async fn the_list_says_who_is_there_and_no_folder_of_this_computer() {
    let told = Desk::usual()
        .hands
        .act(MAC, Action::Agents, "", &|| true)
        .await;
    let json = serde_json::to_string(&told).unwrap();
    assert!(!json.contains("/Users"), "{json}");
    let Outcome::Agents(list) = told else {
        panic!("{json}");
    };
    let seen: Vec<_> = list
        .agents
        .iter()
        .map(|agent| (agent.id.as_str(), agent.can_stop, agent.in_terminal))
        .collect();
    assert_eq!(
        seen,
        [
            (WORKING, true, false),
            (ASLEEP, false, false),
            (IN_TERMINAL, false, true)
        ]
    );
    assert_eq!(list.agents[0].project, "side-project");
    assert_eq!(list.left_out, 0);
}

#[tokio::test]
async fn a_list_that_cannot_be_read_is_not_an_empty_one() {
    let desk = Desk::new("isto não é uma lista", true, Box::new(|| Ok(None)));
    assert_eq!(
        desk.hands.act(MAC, Action::Agents, "", &|| true).await,
        Outcome::NotDone(Why::ListUnread)
    );
    assert_eq!(desk.stop(WORKING).await, Outcome::NotDone(Why::ListUnread));
}

#[tokio::test]
async fn a_computer_without_claude_says_so_to_whoever_asks() {
    for (restarts, why) in [(false, Why::NoClaude), (true, Why::NoClaudeOnServer)] {
        let runner = Arc::new(FakeRunner::new(|_: &Call| CommandResult::failure(127, "")));
        let host = ClaudeHost::new(Computer::Mac, None);
        let place = Place::new();
        place.with_choices();
        let hands = CoreHands::with(
            Sessions::new(host, runner.clone()),
            Box::new(|| Ok(None)),
            shelf(&place),
            restarts,
            Moves::Off,
        );
        let which = serde_json::json!({ "agent": WORKING }).to_string();
        let opening = serde_json::json!({
            "kind": "claude", "preset": "docs", "project": "side-project", "name": "b1", "message": "",
        });
        let saying = serde_json::json!({ "agent": WORKING, "text": "olá" }).to_string();
        for (action, data) in [
            (Action::Agents, ""),
            (Action::Stop, which.as_str()),
            (Action::Open, opening.to_string().as_str()),
            (Action::Message, saying.as_str()),
        ] {
            let told = hands.act(MAC, action, data, &|| true).await;
            assert_eq!(told, Outcome::NotDone(why), "{action:?}");
            let here = hands.does(MAC, action, data, &|| true).await;
            assert_eq!(here, Outcome::NotDone(Why::NoClaudeHere), "{action:?}");
        }
    }
}

#[test]
fn a_reason_from_a_newer_bridge_is_a_general_one() {
    let told: Outcome = serde_json::from_str(r#"{"notDone":"somethingNew"}"#).unwrap();
    assert_eq!(told, Outcome::NotDone(Why::Failed));
}

#[tokio::test]
async fn only_an_agent_that_runs_without_a_terminal_is_stopped() {
    let desk = Desk::usual();
    for (agent, why) in [
        (ASLEEP, Why::NotRunning),
        (IN_TERMINAL, Why::InTerminal),
        ("aa11bb22", Why::NotFound),
        ("--all", Why::NotFound),
    ] {
        assert_eq!(desk.stop(agent).await, Outcome::NotDone(why), "{agent}");
    }
    assert_eq!(desk.stopped(), 0);
    let done = Outcome::Stopped(Stopped {
        still_listed: false,
    });
    assert_eq!(desk.stop(WORKING).await, done);
    assert_eq!(desk.stopped(), 1);
}

#[tokio::test]
async fn a_parked_agent_is_left_alone_and_so_is_everyone_when_nobody_knows() {
    let parked: Parked = Box::new(|| {
        Ok(Some(ParkedSessions::new(
            Stamp::now(),
            vec![ParkedSession {
                session_id: WORKING.to_owned(),
                short_id: None,
                name: None,
                cwd: String::new(),
                seat: None,
                options: None,
                left: None,
            }],
        )))
    });
    let unread: Parked = Box::new(|| Err(ParkedError::Unreadable("x".to_owned())));
    for parked in [parked, unread] {
        let desk = Desk::new(LIST, true, parked);
        assert_eq!(desk.stop(WORKING).await, Outcome::NotDone(Why::Parked));
        assert_eq!(desk.stopped(), 0);
    }
}

#[tokio::test]
async fn an_order_with_anything_else_in_it_is_refused() {
    let desk = Desk::usual();
    let more = format!(r#"{{"agent":"{WORKING}","folder":"/"}}"#);
    for data in ["", "{}", WORKING, &more] {
        assert_eq!(
            desk.hands.act(MAC, Action::Stop, data, &|| true).await,
            Outcome::NotDone(Why::NotUnderstood)
        );
    }
    assert!(desk.runner.calls().is_empty());
}

#[tokio::test]
async fn what_went_wrong_here_is_not_told_word_by_word() {
    let desk = Desk::new(LIST, false, Box::new(|| Ok(None)));
    assert_eq!(desk.stop(WORKING).await, Outcome::NotDone(Why::Failed));
}

#[test]
fn a_long_list_is_cut_and_says_how_many_stayed_out() {
    let agent = Agent {
        kind: AgentKind::Claude,
        id: WORKING.to_owned(),
        name: "ç".repeat(LONGEST_NAME),
        project: "ç".repeat(LONGEST_NAME),
        shown: Shown::Working,
        in_terminal: false,
        can_stop: true,
        running_since_ms: Some(1.0),
        messages_waiting: 0,
        is_moving: false,
    };
    let list = fitting(AgentList {
        agents: vec![agent; 1000],
        left_out: 0,
        presets: Vec::new(),
        projects: Vec::new(),
        last_messages: Vec::new(),
    });
    assert_eq!(list.agents.len() + list.left_out, 1000);
    assert!(!list.agents.is_empty() && list.left_out > 0);
    assert!(serde_json::to_vec(&Outcome::Agents(list)).unwrap().len() < MAX_ANSWER_BYTES);
    assert_eq!(short("a\u{1b}[31m\nb"), "a[31mb");
}

async fn open(desk: &Desk, data: serde_json::Value) -> Outcome {
    desk.hands
        .act(MAC, Action::Open, &data.to_string(), &|| true)
        .await
}

fn started(desk: &Desk) -> Vec<Call> {
    let mut calls = desk.runner.calls();
    calls.retain(|call| call.arguments.iter().any(|word| word == "--bg"));
    calls
}

#[tokio::test]
async fn the_list_also_says_what_may_be_opened_from_outside() {
    let desk = Desk::usual();
    desk.place.with_choices();
    let Outcome::Agents(list) = desk.hands.act(MAC, Action::Agents, "", &|| true).await else {
        panic!("no list");
    };
    let ids: Vec<_> = list.presets.iter().map(|preset| &preset.id).collect();
    assert_eq!(ids, ["docs"]);
    assert_eq!(list.projects, ["side-project", "sumiu", "tudo"]);
}

#[tokio::test]
async fn an_agent_opens_with_a_preset_and_a_project_of_this_computer() {
    let desk = Desk::usual();
    desk.place.with_choices();
    let asked = serde_json::json!({"kind": "claude", "preset": "docs", "project": "side-project", "message": "oi"});
    let opened = open(&desk, asked).await;
    assert!(matches!(opened, Outcome::Opened(_)), "{opened:?}");
    let calls = started(&desk);
    assert_eq!(calls.len(), 1);
    let folder = desk.place.project().to_string_lossy().into_owned();
    let words = &calls[0].arguments;
    assert!(words.contains(&folder) || calls[0].folder.as_ref() == Some(&folder));
    let remembered = fs::read_to_string(desk.place.0.join("KiwiBridge/opened-presets.json"));
    assert!(remembered.unwrap().contains("docs"));
}

#[tokio::test]
async fn who_asked_from_another_computer_hears_what_the_list_says() {
    let entry = r#"[{"id":"aa11bb99","cwd":"/Users/dev/code/side-project","kind":"background","startedAt":3,"sessionId":"4c86d518-b982-4015-a022-6f47f914e501","name":"doc-1",THIS}]"#;
    for (this, seen) in [
        (r#""pid":4242,"state":"working""#, Up::Running),
        (r#""state":"working""#, Up::NotYet),
        (r#""state":"failed""#, Up::Failed),
    ] {
        let list: &'static str = Box::leak(entry.replace("THIS", this).into_boxed_str());
        let desk = Desk::new(list, true, Box::new(|| Ok(None)));
        desk.place.with_choices();
        let asked = serde_json::json!({"kind": "claude", "preset": "docs"});
        let Outcome::Opened(opened) = open(&desk, asked).await else {
            panic!("{this}");
        };
        assert_eq!(opened.seen, seen, "{this}");
    }
}

#[test]
fn an_earlier_or_a_later_bridge_is_understood() {
    let told = r#"{"opened":{"name":"b1","withoutReading":false}}"#;
    let Outcome::Opened(opened) = serde_json::from_str(told).unwrap() else {
        panic!("{told}");
    };
    assert_eq!((opened.name.as_str(), opened.seen), ("b1", Up::Running));
    let later = r#"{"opened":{"name":"b1","seen":"somethingNew"}}"#;
    let Outcome::Opened(opened) = serde_json::from_str(later).unwrap() else {
        panic!("{later}");
    };
    assert_eq!(opened.seen, Up::Unseen);
}

#[tokio::test]
async fn one_opened_from_another_computer_counts_as_a_guest_while_it_lives() {
    let list = r#"[
 {"pid":4242,"id":"aa11bb99","cwd":"/Users/dev/code/side-project","kind":"background","startedAt":3,"sessionId":"4c86d518-b982-4015-a022-6f47f914e501","name":"doc-1","state":"working"},
 {"pid":4243,"id":"aa11bb23","cwd":"/Users/dev/code/side-project","kind":"background","startedAt":2,"sessionId":"5d86d518-b982-4015-a022-6f47f914e502","name":"side-project-b2","state":"working"}
]"#;
    let desk = Desk::new(list, true, Box::new(|| Ok(None)));
    desk.place.with_choices();
    assert_eq!(desk.hands.0.guests_at(super::moving::now()).await, Ok(0));
    assert!(desk.runner.calls().is_empty());
    let asked = serde_json::json!({"kind": "claude", "preset": "docs", "project": "side-project"});
    let opened = open(&desk, asked).await;
    assert!(matches!(opened, Outcome::Opened(_)), "{opened:?}");
    assert_eq!(desk.hands.0.guests_at(super::moving::now()).await, Ok(1));
    desk.stop(WORKING).await;
    assert_eq!(desk.hands.0.guests_at(super::moving::now()).await, Ok(0));
}

#[tokio::test]
async fn nothing_outside_the_lists_of_this_computer_is_opened() {
    let desk = Desk::usual();
    desk.place.with_choices();
    let path = desk.place.project();
    for (asked, why) in [
        (
            serde_json::json!({"kind": "claude", "preset": "fechado"}),
            Why::PresetClosed,
        ),
        (
            serde_json::json!({"kind": "claude", "preset": "lead"}),
            Why::PresetClosed,
        ),
        (
            serde_json::json!({"kind": "claude", "preset": "nenhum"}),
            Why::PresetClosed,
        ),
        (
            serde_json::json!({"kind": "claude", "preset": "docs", "project": path}),
            Why::ProjectOutside,
        ),
        (
            serde_json::json!({"kind": "claude", "preset": "docs", "project": "../x"}),
            Why::ProjectOutside,
        ),
        (
            serde_json::json!({"kind": "claude", "preset": "docs", "project": "sumiu"}),
            Why::ProjectOutside,
        ),
        (
            serde_json::json!({"kind": "claude", "preset": "docs", "project": "tudo"}),
            Why::ProjectOutside,
        ),
        (
            serde_json::json!({"kind": "claude", "preset": "docs", "folder": "/"}),
            Why::NotUnderstood,
        ),
        (
            serde_json::json!({"kind": "claude", "preset": "docs", "options": ["--settings"]}),
            Why::NotUnderstood,
        ),
        (
            serde_json::json!({"kind": "claude", "preset": "docs", "project": "side-project", "name": "Side-Project-B1"}),
            Why::NameTaken,
        ),
    ] {
        let said = asked.to_string();
        assert_eq!(open(&desk, asked).await, Outcome::NotDone(why), "{said}");
    }
    assert!(started(&desk).is_empty());
}

#[tokio::test]
async fn a_kind_this_bridge_does_not_know_asks_for_an_update_here() {
    let desk = Desk::usual();
    desk.place.with_choices();
    for (asked, why) in [
        (
            serde_json::json!({"kind": "codex", "preset": "docs"}),
            Why::KindUnknown,
        ),
        (
            serde_json::json!({"kind": "codex", "effort": "alto"}),
            Why::KindUnknown,
        ),
        (serde_json::json!({"preset": "docs"}), Why::NotUnderstood),
        (
            serde_json::json!({"kind": 1, "preset": "docs"}),
            Why::NotUnderstood,
        ),
    ] {
        let said = asked.to_string();
        assert_eq!(open(&desk, asked).await, Outcome::NotDone(why), "{said}");
    }
    assert!(started(&desk).is_empty());
}

type Meanwhile = Arc<StdMutex<Option<Box<dyn FnOnce() + Send>>>>;

struct Linux {
    agent: String,
    status: Arc<StdMutex<&'static str>>,
    during: Meanwhile,
    stops: Arc<AtomicBool>,
    runner: Arc<FakeRunner>,
    hands: Arc<CoreHands>,
    _place: Place,
}

impl Linux {
    fn new(status: &'static str, comes_back: bool) -> Self {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let agent = format!("4c86d518-b982-4015-a022-{number:012x}");
        let listed = agent.clone();
        let status = Arc::new(StdMutex::new(status));
        let now = Arc::clone(&status);
        let during: Meanwhile = Arc::default();
        let meanwhile = Arc::clone(&during);
        let stops = Arc::new(AtomicBool::new(true));
        let can_stop = Arc::clone(&stops);
        let runner = Arc::new(FakeRunner::new(move |call: &Call| {
            let has = |word: &str| call.arguments.iter().any(|argument| argument == word);
            let mut now = now.lock().unwrap();
            if has("agents") {
                let alive = if *now == "asleep" {
                    String::new()
                } else {
                    format!(r#""pid":4242,"status":"{now}","#)
                };
                return CommandResult::success(format!(
                    r#"[{{{alive}"id":"4c86d518","cwd":"/home/dev/x","kind":"background","startedAt":3,"sessionId":"{listed}","state":"done"}}]"#
                ));
            }
            if has("stop") && !can_stop.load(Ordering::Relaxed) {
                return CommandResult::failure(1, "não deu");
            }
            if has("stop") {
                *now = "asleep";
            }
            if has("--resume") {
                if let Some(then) = meanwhile.lock().unwrap().take() {
                    then();
                }
                if !comes_back {
                    return CommandResult::failure(1, "não deu");
                }
                *now = "busy";
                return CommandResult::success("backgrounded · 4c86d518\n");
            }
            CommandResult::success("")
        }));
        let host = ClaudeHost::new(Computer::Mac, Some("/opt/claude".to_owned()));
        let place = Place::new();
        let hands = CoreHands::with(
            Sessions::new(host, runner.clone()),
            Box::new(|| Ok(None)),
            shelf(&place),
            true,
            Moves::Off,
        );
        let hands = Arc::new(hands);
        Self {
            agent,
            status,
            during,
            stops,
            runner,
            hands,
            _place: place,
        }
    }

    async fn say(&self, text: &str) -> Outcome {
        let data = serde_json::json!({"agent": self.agent, "text": text}).to_string();
        self.hands.act(MAC, Action::Message, &data, &|| true).await
    }

    fn done(&self) -> Vec<String> {
        let calls = self.runner.calls();
        calls
            .iter()
            .filter_map(|call| {
                let words = &call.arguments;
                if words.iter().any(|word| word == "stop") {
                    return Some("stop".to_owned());
                }
                words
                    .iter()
                    .any(|word| word == "--resume")
                    .then(|| words.last().cloned())
                    .flatten()
            })
            .collect()
    }
}

#[tokio::test]
async fn on_linux_an_agent_at_rest_is_stopped_and_comes_back_with_the_message() {
    for (status, done) in [("idle", vec!["stop", "oi"]), ("asleep", vec!["oi"])] {
        let linux = Linux::new(status, true);
        assert_eq!(linux.say("oi").await, Outcome::Said(Said::Delivered));
        assert_eq!(linux.done(), done);
    }
}

#[tokio::test(start_paused = true)]
async fn on_linux_a_working_agent_is_never_stopped_and_gets_the_messages_in_order_later() {
    let linux = Linux::new("busy", true);
    assert_eq!(linux.say("um").await, Outcome::Said(Said::Queued));
    assert_eq!(linux.say("dois").await, Outcome::Said(Said::Queued));
    tokio::time::sleep(LOOK_AGAIN * 3).await;
    assert!(linux.done().is_empty());
    let Outcome::Agents(list) = linux.hands.act(MAC, Action::Agents, "", &|| true).await else {
        panic!("no list");
    };
    assert_eq!(list.agents[0].messages_waiting, 2);
    *linux.status.lock().unwrap() = "idle";
    assert_eq!(linux.say("três").await, Outcome::Said(Said::Queued));
    tokio::time::sleep(LOOK_AGAIN * 2).await;
    assert_eq!(linux.done(), ["stop", "um"]);
    for _ in 0..2 {
        *linux.status.lock().unwrap() = "idle";
        tokio::time::sleep(LOOK_AGAIN * 2).await;
    }
    assert_eq!(linux.done(), ["stop", "um", "stop", "dois", "stop", "três"]);
}

#[tokio::test]
async fn on_linux_an_agent_that_asked_something_is_left_as_it_is() {
    let linux = Linux::new("waiting", true);
    assert_eq!(linux.say("oi").await, Outcome::NotDone(Why::NeedsAnswer));
    assert!(linux.done().is_empty());
}

#[tokio::test]
async fn on_linux_an_agent_that_stopped_and_did_not_return_is_said() {
    let linux = Linux::new("idle", false);
    assert_eq!(linux.say("oi").await, Outcome::NotDone(Why::StoppedNotBack));
}

async fn endings(linux: &Linux) -> Vec<(Ending, usize)> {
    let Outcome::Agents(list) = linux.hands.act(MAC, Action::Agents, "", &|| true).await else {
        panic!("no list");
    };
    let last = list.last_messages.iter();
    last.map(|last| (last.ending, last.how_many)).collect()
}

fn set(linux: &Linux, status: &'static str) {
    *linux.status.lock().unwrap() = status;
}

#[tokio::test(start_paused = true)]
async fn on_linux_an_agent_stopped_by_someone_else_is_never_woken_by_what_waited() {
    let linux = Linux::new("busy", true);
    for text in ["um", "dois"] {
        assert_eq!(linux.say(text).await, Outcome::Said(Said::Queued));
    }
    set(&linux, "asleep");
    tokio::time::sleep(LOOK_AGAIN * 3).await;
    assert!(linux.done().is_empty());
    assert_eq!(endings(&linux).await, [(Ending::Lost(Why::Stopped), 2)]);
}

#[tokio::test(start_paused = true)]
async fn on_linux_stopping_an_agent_empties_what_waited_for_it() {
    let linux = Linux::new("busy", true);
    assert_eq!(linux.say("um").await, Outcome::Said(Said::Queued));
    let data = serde_json::json!({ "agent": linux.agent }).to_string();
    let stopped = linux.hands.act(MAC, Action::Stop, &data, &|| true).await;
    assert!(matches!(stopped, Outcome::Stopped(_)), "{stopped:?}");
    tokio::time::sleep(LOOK_AGAIN * 3).await;
    assert_eq!(linux.done(), ["stop"]);
    assert_eq!(endings(&linux).await, [(Ending::Lost(Why::Stopped), 1)]);
}

#[tokio::test(start_paused = true)]
async fn on_linux_a_return_that_fails_is_tried_twice_and_then_said() {
    let linux = Linux::new("busy", false);
    for text in ["um", "dois"] {
        assert_eq!(linux.say(text).await, Outcome::Said(Said::Queued));
    }
    set(&linux, "idle");
    tokio::time::sleep(LOOK_AGAIN * 6).await;
    assert_eq!(linux.done(), ["stop", "um", "um"]);
    let lost = Ending::Lost(Why::NotDelivered);
    assert_eq!(endings(&linux).await, [(lost, 2)]);
}

#[tokio::test(start_paused = true)]
async fn on_linux_what_a_forgotten_computer_said_is_never_handed_over() {
    let linux = Linux::new("busy", true);
    let data = serde_json::json!({"agent": linux.agent, "text": "do outro"}).to_string();
    let other = linux
        .hands
        .act(OTHER, Action::Message, &data, &|| true)
        .await;
    assert_eq!(other, Outcome::Said(Said::Queued));
    assert_eq!(linux.say("meu").await, Outcome::Said(Said::Queued));
    linux.hands.forget(OTHER);
    assert_eq!(endings(&linux).await, [(Ending::Lost(Why::Forgotten), 1)]);
    set(&linux, "idle");
    tokio::time::sleep(LOOK_AGAIN * 2).await;
    assert_eq!(linux.done(), ["stop", "meu"]);
    assert_eq!(endings(&linux).await, [(Ending::Delivered, 1)]);
    assert_eq!(linux.say("outra").await, Outcome::Said(Said::Queued));
    linux.hands.forget_everyone();
    set(&linux, "idle");
    tokio::time::sleep(LOOK_AGAIN * 2).await;
    assert_eq!(linux.done(), ["stop", "meu"]);
}

#[tokio::test(start_paused = true)]
async fn on_linux_forgetting_whoever_is_being_delivered_leaves_the_next_message_alone() {
    for comes_back in [true, false] {
        let linux = Linux::new("busy", comes_back);
        let data = serde_json::json!({"agent": linux.agent, "text": "do outro"}).to_string();
        let other = linux
            .hands
            .act(OTHER, Action::Message, &data, &|| true)
            .await;
        assert_eq!(other, Outcome::Said(Said::Queued));
        assert_eq!(linux.say("meu").await, Outcome::Said(Said::Queued));
        let hands = Arc::clone(&linux.hands);
        *linux.during.lock().unwrap() = Some(Box::new(move || {
            assert!(hands.forget(OTHER));
        }));
        set(&linux, "idle");
        tokio::time::sleep(LOOK_AGAIN + LOOK_AGAIN / 2).await;
        assert_eq!(linux.done(), ["stop", "do outro"]);
        assert_eq!(held(&linux.hands.0.waiting).count(&linux.agent), 1);
        assert_eq!(endings(&linux).await, [(Ending::Lost(Why::Unsure), 1)]);
    }
}

#[tokio::test(start_paused = true)]
async fn on_linux_a_stop_of_ours_that_failed_does_not_count_as_ours() {
    let linux = Linux::new("busy", true);
    assert_eq!(linux.say("um").await, Outcome::Said(Said::Queued));
    linux.stops.store(false, Ordering::Relaxed);
    set(&linux, "idle");
    tokio::time::sleep(LOOK_AGAIN + LOOK_AGAIN / 2).await;
    assert_eq!(linux.done(), ["stop"]);
    set(&linux, "asleep");
    tokio::time::sleep(LOOK_AGAIN * 3).await;
    assert_eq!(linux.done(), ["stop"]);
    assert_eq!(endings(&linux).await, [(Ending::Lost(Why::Stopped), 1)]);
}

#[tokio::test]
async fn an_order_waiting_its_turn_is_not_done_once_its_computer_is_forgotten() {
    let desk = Desk::usual();
    desk.place.with_choices();
    let which = serde_json::json!({ "agent": WORKING }).to_string();
    let saying = serde_json::json!({"agent": WORKING, "text": "oi"}).to_string();
    let opening = r#"{"kind":"claude","preset":"docs","project":"side-project"}"#;
    for (action, data) in [
        (Action::Stop, which.as_str()),
        (Action::Open, opening),
        (Action::Message, saying.as_str()),
    ] {
        let is_there = AtomicBool::new(true);
        let still = || is_there.load(Ordering::Relaxed);
        let turn = desk.hands.0.changing.lock().await;
        let (told, ()) = tokio::join!(desk.hands.act(MAC, action, data, &still), async {
            is_there.store(false, Ordering::Relaxed);
            drop(turn);
        });
        assert_eq!(told, Outcome::NotDone(Why::Forgotten));
    }
    assert!(desk.runner.calls().is_empty());
}

#[test]
fn the_messages_that_wait_have_a_limit_and_an_end() {
    let mut waiting = Waiting::default();
    for number in 0..MOST_WAITING {
        assert!(waiting.keep(MAC, "a", number.to_string()));
    }
    assert!(!waiting.keep(MAC, "a", "a mais".to_owned()));
    waiting.pass(LONGEST_WAIT / 2);
    assert!(waiting.keep(MAC, "b", "novo".to_owned()));
    waiting.pass(LONGEST_WAIT / 2);
    assert_eq!(waiting.count("a"), 0);
    assert_eq!(
        waiting.send_first("b").map(|(_, said)| said),
        Some("novo".to_owned())
    );
    let last = waiting.endings();
    assert_eq!(last.len(), 1);
    assert_eq!(last[0].ending, Ending::Lost(Why::WaitedTooLong));
    assert_eq!(last[0].how_many, MOST_WAITING);
}

#[tokio::test]
async fn an_opening_that_ran_out_of_time_may_have_opened() {
    let runner = Arc::new(FakeRunner::new(|call: &Call| {
        let is_opening = call.arguments.iter().any(|word| word == "--bg");
        let mut result = CommandResult::success("[]");
        result.timed_out = is_opening;
        result
    }));
    let host = ClaudeHost::new(Computer::current(), Some("/opt/claude".to_owned()));
    let place = Place::new();
    place.with_choices();
    let hands = CoreHands::new(
        Sessions::new(host, runner.clone()),
        Box::new(|| Ok(None)),
        shelf(&place),
    );
    let data = r#"{"kind":"claude","preset":"docs","project":"side-project"}"#;
    let told = hands.act(MAC, Action::Open, data, &|| true).await;
    assert_eq!(told, Outcome::NotDone(Why::Unsure));
}

mod carrying;
pub(crate) mod conducting;
pub(crate) mod moving;
pub(crate) mod receiving;

#[test]
fn a_message_behind_a_permission_does_not_say_he_is_only_working() {
    for (outcome, said) in [
        (MessageOutcome::Queued, Said::Queued),
        (
            MessageOutcome::QueuedBehindPermission,
            Said::QueuedBehindPermission,
        ),
    ] {
        assert_eq!(delivered(&outcome), Ok(Outcome::Said(said)));
    }
}
