use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bridge_core::{
    Call, ClaudeHost, CommandResult, Computer, FakeRunner, ParkedError, ParkedSession,
    ParkedSessions, Stamp,
};

use super::*;

const WORKING: &str = "4c86d518-b982-4015-a022-6f47f914e501";
const ASLEEP: &str = "4c86d518-b982-4015-a022-6f47f914e502";
const IN_TERMINAL: &str = "4c86d518-b982-4015-a022-6f47f914e503";
const LIST: &str = r#"[
 {"pid":4242,"id":"aa11bb22","cwd":"/Users/dev/code/side-project","kind":"background","startedAt":3,"sessionId":"4c86d518-b982-4015-a022-6f47f914e501","name":"side-project-b1","state":"working"},
 {"id":"aa11bb23","cwd":"/Users/dev/code/side-project","kind":"background","startedAt":2,"sessionId":"4c86d518-b982-4015-a022-6f47f914e502","name":"side-project-b2","state":"done"},
 {"pid":4243,"cwd":"/Users/dev/code/side-project","kind":"interactive","startedAt":1,"sessionId":"4c86d518-b982-4015-a022-6f47f914e503","name":"side-project-b3"}
]"#;

struct Desk {
    runner: Arc<FakeRunner>,
    hands: CoreHands,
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
            } else {
                asleep.fetch_or(has("stop"), Ordering::Relaxed);
                CommandResult::success("")
            }
        }));
        let host = ClaudeHost::new(Computer::Mac, Some("/opt/claude".to_owned()));
        let sessions = Sessions::new(host, runner.clone());
        let kiwi = Kiwi::new(None, runner.clone());
        let hands = CoreHands::new(sessions, kiwi, parked);
        Self { runner, hands }
    }

    fn usual() -> Self {
        Self::new(LIST, true, Box::new(|| Ok(None)))
    }

    async fn stop(&self, agent: &str) -> Outcome {
        let data = serde_json::to_string(&Which {
            agent: agent.to_owned(),
        })
        .unwrap();
        self.hands.act(Action::Stop, &data).await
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
    let told = Desk::usual().hands.act(Action::Agents, "").await;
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
        desk.hands.act(Action::Agents, "").await,
        Outcome::NotDone(Why::ListUnread)
    );
    assert_eq!(desk.stop(WORKING).await, Outcome::NotDone(Why::ListUnread));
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
        seat_stuck: false,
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
            desk.hands.act(Action::Stop, data).await,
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
        id: WORKING.to_owned(),
        name: "ç".repeat(LONGEST_NAME),
        project: "ç".repeat(LONGEST_NAME),
        shown: Shown::Working,
        in_terminal: false,
        can_stop: true,
        running_since_ms: Some(1.0),
    };
    let list = fitting(vec![agent; 1000]);
    assert_eq!(list.agents.len() + list.left_out, 1000);
    assert!(!list.agents.is_empty() && list.left_out > 0);
    assert!(serde_json::to_vec(&Outcome::Agents(list)).unwrap().len() < MAX_ANSWER_BYTES);
    assert_eq!(short("a\u{1b}[31m\nb"), "a[31mb");
}
