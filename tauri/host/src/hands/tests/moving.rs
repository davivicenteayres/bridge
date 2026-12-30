use super::*;
use crate::crossing::arrival::Arrivals;
use crate::crossing::bundle::{Total, total_of};
use crate::crossing::home::{Home, folder_name};
use crate::crossing::ledger::{CrossingId, Phase};

const AGENT: &str = "7d86d518-b982-4015-a022-6f47f914e5a1";
const SHORT: &str = "7d86d518";
type Change<'a> = &'a dyn Fn(&mut Agent);

const NO_SEATS: &str = r#"{"version":1,"seats":[]}"#;

struct Agent {
    status: Option<&'static str>,
    git: Option<(&'static str, &'static str)>,
    seats: String,
    comes_back: bool,
    is_listed: bool,
    last_words: bool,
}

struct There {
    place: Place,
    agent: Arc<StdMutex<Agent>>,
    runner: Arc<FakeRunner>,
    hands: CoreHands,
    arrivals: Arc<Arrivals>,
}

fn talk_of(place: &Place) -> PathBuf {
    let folder = place.0.join("projects");
    folder
        .join(folder_name(&place.project()).unwrap())
        .join(format!("{AGENT}.jsonl"))
}

fn id(digit: char) -> CrossingId {
    CrossingId::new(&digit.to_string().repeat(32)).unwrap()
}

impl There {
    fn new() -> Self {
        let place = Place::new();
        let talk = talk_of(&place);
        fs::create_dir_all(talk.parent().unwrap()).unwrap();
        fs::write(&talk, "a\n").unwrap();
        Self::at(place, false)
    }

    fn at(place: Place, starts_asleep: bool) -> Self {
        let agent = Arc::new(StdMutex::new(Agent {
            status: (!starts_asleep).then_some("idle"),
            git: Some(("", "")),
            seats: NO_SEATS.to_owned(),
            comes_back: true,
            is_listed: true,
            last_words: false,
        }));
        let (now, cwd, talk) = (agent.clone(), place.project(), talk_of(&place));
        let runner = Arc::new(FakeRunner::new(move |call: &Call| {
            let has = |word: &str| call.arguments.iter().any(|argument| argument == word);
            let mut now = now.lock().unwrap();
            if call.executable == "git" {
                let said = now.git.map(|(changes, unsent)| {
                    CommandResult::success(if has("status") { changes } else { unsent })
                });
                return said.unwrap_or_else(|| CommandResult::failure(128, "not a repository"));
            }
            if call.executable == "/opt/kiwi" {
                return CommandResult::success(now.seats.clone());
            }
            if has("agents") {
                let mut one = serde_json::json!({
                    "id": SHORT, "cwd": cwd, "kind": "background", "startedAt": 3,
                    "sessionId": AGENT, "name": "docs-1", "state": "done",
                });
                if let Some(status) = now.status {
                    one["pid"] = 4242.into();
                    one["status"] = status.into();
                }
                let all = if now.is_listed { vec![one] } else { Vec::new() };
                return CommandResult::success(serde_json::Value::from(all).to_string());
            }
            if has("stop") {
                now.status = None;
                if now.last_words {
                    fs::write(&talk, "a\nadeus\n").unwrap();
                }
            } else if has("rm") {
                now.is_listed = false;
            } else if has("--resume") {
                if !now.comes_back {
                    return CommandResult::failure(1, "não deu");
                }
                now.status = Some("idle");
                return CommandResult::success(format!("backgrounded · {SHORT}\n"));
            }
            CommandResult::success("")
        }));
        let home = Home::at(place.0.join("projects"));
        let crossings = place.0.join("KiwiBridge").join("crossings");
        let arrivals = Arc::new(Arrivals::open(&crossings, home, 100).unwrap());
        let looks = AtomicU64::new(0);
        let mover = Mover {
            arrivals: arrivals.clone(),
            is_gone: Box::new(move |_| looks.fetch_add(1, Ordering::Relaxed) > 1),
            runner: runner.clone(),
        };
        let host = ClaudeHost::new(Computer::current(), Some("/opt/claude".to_owned()));
        let hands = CoreHands::with(
            Sessions::new(host, runner.clone()),
            Kiwi::new(Some("/opt/kiwi".to_owned()), runner.clone()),
            Box::new(|| Ok(None)),
            shelf(&place),
            false,
            Moves::On(mover),
        );
        Self {
            place,
            agent,
            runner,
            hands,
            arrivals,
        }
    }

    fn agent(&self) -> MutexGuard<'_, Agent> {
        self.agent.lock().unwrap()
    }

    async fn give(&self, from: MachineId, crossing: CrossingId) -> Outcome {
        let giving = Moving::Give(Giving {
            crossing,
            agent: AGENT.to_owned(),
        });
        let data = serde_json::to_string(&giving).unwrap();
        self.hands.act(from, Action::Move, &data, &|| true).await
    }

    async fn follow(&self, from: MachineId, following: &Following) -> Outcome {
        let data = serde_json::to_string(following).unwrap();
        self.hands.act(from, Action::Follow, &data, &|| true).await
    }

    async fn left(&self, digit: char) -> Total {
        match self.give(MAC, id(digit)).await {
            Outcome::Leaving(leaving) => leaving.total,
            other => panic!("{other:?}"),
        }
    }

    async fn say(&self) -> Outcome {
        let data = serde_json::json!({"agent": AGENT, "text": "oi"}).to_string();
        self.hands.act(MAC, Action::Message, &data, &|| true).await
    }

    fn did(&self, word: &str) -> usize {
        let calls = self.runner.calls();
        let has = |call: &&Call| call.arguments.iter().any(|argument| argument == word);
        calls.iter().filter(has).count()
    }

    fn phase(&self, digit: char) -> Option<Phase> {
        let known = self.arrivals.ledger().get(&id(digit)).unwrap();
        known.map(|known| known.phase)
    }
}

const fn not(why: Why) -> Outcome {
    Outcome::NotDone(why)
}

#[tokio::test(start_paused = true)]
async fn an_agent_leaves_with_its_last_words_and_only_then_goes_from_the_list() {
    let there = There::new();
    there.agent().last_words = true;
    let total = there.left('a').await;
    let packed = there.arrivals.leaving_of(&id('a'));
    assert_eq!(total_of(&packed).unwrap(), total);
    let packed_text = fs::read(&packed).unwrap();
    assert!(packed_text.windows(6).any(|part| part == b"adeus\n"));
    assert_eq!(there.phase('a'), Some(Phase::Sent));
    assert_eq!(there.say().await, not(Why::Moving));
    assert_eq!(there.left('a').await, total);
    assert_eq!(there.did("stop"), 1);
    let release = Following::Release {
        crossing: id('a'),
        total,
    };
    let done = Outcome::Followed(Followed::Released {
        still_listed: false,
    });
    assert_eq!(
        there.follow(OTHER, &release).await,
        not(Why::CrossingClosed)
    );
    assert_eq!(there.follow(MAC, &release).await, done);
    assert_eq!(there.follow(MAC, &release).await, done);
    assert_eq!((there.did("rm"), there.did("--resume")), (1, 0));
    assert!(talk_of(&there.place).is_file());
    assert!(!packed.exists());
    let back = Following::Back { crossing: id('a') };
    assert_eq!(there.follow(MAC, &back).await, not(Why::CrossingClosed));
    assert_eq!(there.did("--resume"), 0);
}

#[tokio::test(start_paused = true)]
async fn one_that_never_arrives_comes_back_and_is_never_released() {
    let there = There::new();
    let total = there.left('a').await;
    let back = Following::Back { crossing: id('a') };
    assert_eq!(there.follow(OTHER, &back).await, not(Why::CrossingClosed));
    let done = Outcome::Followed(Followed::Back);
    assert_eq!(there.follow(MAC, &back).await, done);
    assert_eq!(there.phase('a'), Some(Phase::Back));
    let release = Following::Release {
        crossing: id('a'),
        total,
    };
    assert_eq!(there.follow(MAC, &release).await, not(Why::CrossingClosed));
    assert_eq!((there.did("rm"), there.did("--resume")), (0, 1));
    there.left('b').await;
}

#[tokio::test(start_paused = true)]
async fn what_cannot_move_is_told_before_anything_stops() {
    let seat = format!(
        r#"{{"version":1,"seats":[{{"channel":"docs","handle":"b1","session":"{AGENT}","running":true}}]}}"#
    );
    let cases: [(Change<'_>, Why); 7] = [
        (&|agent| agent.status = Some("busy"), Why::Busy),
        (&|agent| agent.status = Some("waiting"), Why::NeedsAnswer),
        (&|agent| agent.status = None, Why::NotRunning),
        (
            &|agent| agent.git = Some((" M a.txt\n", "")),
            Why::CodeToSend,
        ),
        (&|agent| agent.git = Some(("", "abc123\n")), Why::CodeToSend),
        (&|agent| agent.seats = "?".to_owned(), Why::SeatsUnread),
        (&|agent| agent.seats.clone_from(&seat), Why::HasSeat),
    ];
    for (change, why) in cases {
        let there = There::new();
        change(&mut there.agent());
        assert_eq!(there.give(MAC, id('a')).await, not(why));
        assert_eq!((there.did("stop"), there.phase('a')), (0, None));
    }
    let there = There::new();
    let beside = talk_of(&there.place).with_extension("");
    fs::create_dir_all(beside.join(".oculta")).unwrap();
    fs::write(beside.join(".oculta/a"), "x").unwrap();
    assert_eq!(there.give(MAC, id('a')).await, not(Why::TalkUnpackable));
    fs::remove_file(talk_of(&there.place)).unwrap();
    assert_eq!(there.give(MAC, id('a')).await, not(Why::TalkUnread));
    assert_eq!((there.did("stop"), there.phase('a')), (0, None));
}

#[tokio::test(start_paused = true)]
async fn one_forgotten_while_it_stops_is_turned_on_again_here() {
    let there = There::new();
    let giving = Moving::Give(Giving {
        crossing: id('a'),
        agent: AGENT.to_owned(),
    });
    let data = serde_json::to_string(&giving).unwrap();
    let agent = there.agent.clone();
    let still = move || agent.lock().unwrap().status.is_some();
    let told = there.hands.act(MAC, Action::Move, &data, &still).await;
    assert_eq!(told, not(Why::Forgotten));
    assert_eq!(there.phase('a'), Some(Phase::Back));
    assert_eq!((there.did("stop"), there.did("--resume")), (1, 1));
    assert!(!there.arrivals.leaving_of(&id('a')).exists());
}

#[tokio::test(start_paused = true)]
async fn a_bridge_that_closed_before_sending_turns_it_on_when_it_opens() {
    for (was_sent, resumes) in [(false, 1), (true, 0)] {
        let there = There::new();
        let ledger = there.arrivals.ledger();
        ledger.paused(&id('a'), MAC, AGENT, 100).unwrap();
        if was_sent {
            let total = Total {
                bytes: 1,
                sha256: crate::order::Base64Bytes([1; 32]),
            };
            ledger.weighed(&id('a'), MAC, total).unwrap();
            ledger.sent(&id('a'), MAC, 100).unwrap();
        }
        there.agent().status = None;
        there.hands.turn_on_what_never_left().await;
        assert_eq!(there.did("--resume"), resumes);
        let phase = if was_sent { Phase::Sent } else { Phase::Back };
        assert_eq!(there.phase('a'), Some(phase));
    }
}

#[tokio::test(start_paused = true)]
async fn it_is_not_let_go_while_it_runs_or_after_its_talk_changed() {
    let there = There::new();
    let total = there.left('a').await;
    let release = Following::Release {
        crossing: id('a'),
        total,
    };
    there.agent().status = Some("idle");
    assert_eq!(there.follow(MAC, &release).await, not(Why::StillRunning));
    there.agent().status = None;
    fs::write(talk_of(&there.place), "a\nmais\n").unwrap();
    assert_eq!(there.follow(MAC, &release).await, not(Why::TalkChanged));
    assert_eq!((there.did("rm"), there.phase('a')), (0, Some(Phase::Sent)));
}

#[tokio::test(start_paused = true)]
async fn one_that_does_not_come_back_is_told() {
    let there = There::new();
    there.left('a').await;
    there.agent().comes_back = false;
    let back = Following::Back { crossing: id('a') };
    let asleep = Outcome::Followed(Followed::BackAsleep);
    assert_eq!(there.follow(MAC, &back).await, asleep);
    there.agent().comes_back = true;
    let done = Outcome::Followed(Followed::Back);
    assert_eq!(there.follow(MAC, &back).await, done);
}
