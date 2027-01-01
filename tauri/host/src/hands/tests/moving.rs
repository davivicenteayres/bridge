use std::time::Duration;

use bridge_core::sessions::{AcceptFuture, PersonStep, WarningAccepter};

use super::*;
use crate::crossing::arrival::Arrivals;
use crate::crossing::bundle::{Total, total_of};
use crate::crossing::home::{Home, folder_name};
use crate::crossing::ledger::{Code, CrossingId, Phase, Stopped};

pub(crate) const AGENT: &str = "7d86d518-b982-4015-a022-6f47f914e5a1";
pub(crate) const SHORT: &str = "7d86d518";
type Change<'a> = &'a dyn Fn(&mut Agent);

const NO_SEATS: &str = r#"{"version":1,"seats":[]}"#;

pub(crate) struct Agent {
    pub(crate) status: Option<&'static str>,
    pub(crate) git: Option<(&'static str, &'static str)>,
    pub(crate) runs_git: bool,
    pub(crate) seats: String,
    pub(crate) comes_back: bool,
    pub(crate) can_stop: bool,
    pub(crate) can_remove: bool,
    pub(crate) comes_as_copy: bool,
    pub(crate) copy_runs: bool,
    pub(crate) copy_name: &'static str,
    pub(crate) is_listed: bool,
    pub(crate) says_no_room: bool,
    pub(crate) last_words: bool,
    pub(crate) version: &'static str,
    pub(crate) blocks: Option<PathBuf>,
    pub(crate) no_seat: Option<&'static str>,
    pub(crate) has_claude: bool,
    pub(crate) is_folder_trusted: bool,
    pub(crate) asked_to_trust: usize,
}

struct SaysYes(Arc<StdMutex<Agent>>);

impl WarningAccepter for SaysYes {
    fn accept<'a>(&'a self, _step: PersonStep, _folder: &'a str) -> AcceptFuture<'a> {
        let mut now = self.0.lock().unwrap();
        now.asked_to_trust += 1;
        now.is_folder_trusted = true;
        Box::pin(std::future::ready(true))
    }
}

pub(crate) struct There {
    pub(crate) place: Place,
    pub(crate) agent: Arc<StdMutex<Agent>>,
    pub(crate) runner: Arc<FakeRunner>,
    pub(crate) hands: CoreHands,
    pub(crate) arrivals: Arc<Arrivals>,
    pub(crate) process_stays: Arc<AtomicBool>,
    pub(crate) process_begun: Arc<AtomicU64>,
}

pub(crate) fn talk_of(place: &Place) -> PathBuf {
    let folder = place.0.join("projects");
    folder
        .join(folder_name(&place.project()).unwrap())
        .join(format!("{AGENT}.jsonl"))
}

pub(crate) fn id(digit: char) -> CrossingId {
    CrossingId::new(&digit.to_string().repeat(32)).unwrap()
}

impl There {
    pub(crate) fn new() -> Self {
        let place = Place::new();
        let talk = talk_of(&place);
        fs::create_dir_all(talk.parent().unwrap()).unwrap();
        fs::write(&talk, "a\n").unwrap();
        Self::at(place, false)
    }

    pub(crate) fn reopen(self) -> Self {
        let Self {
            place,
            agent,
            hands,
            arrivals,
            ..
        } = self;
        drop((hands, arrivals));
        Self::with(place, agent)
    }

    pub(crate) fn at(place: Place, starts_asleep: bool) -> Self {
        let agent = Arc::new(StdMutex::new(Agent {
            status: (!starts_asleep).then_some("idle"),
            git: Some(("", "")),
            runs_git: false,
            seats: NO_SEATS.to_owned(),
            comes_back: true,
            can_stop: true,
            can_remove: true,
            comes_as_copy: false,
            copy_runs: false,
            copy_name: "docs-1",
            is_listed: true,
            says_no_room: false,
            last_words: false,
            version: "2.1.358 (Claude Code)",
            blocks: None,
            no_seat: None,
            has_claude: true,
            is_folder_trusted: true,
            asked_to_trust: 0,
        }));
        Self::with(place, agent)
    }

    fn with(place: Place, agent: Arc<StdMutex<Agent>>) -> Self {
        let (now, cwd, talk) = (agent.clone(), place.project(), talk_of(&place));
        let runner = Arc::new(FakeRunner::new(move |call: &Call| {
            let has = |word: &str| call.arguments.iter().any(|argument| argument == word);
            let mut now = now.lock().unwrap();
            if call.executable == "git" && now.runs_git {
                drop(now);
                return super::carrying::really(call);
            }
            if call.executable == "git" {
                let said = now.git.map(|(changes, unsent)| {
                    CommandResult::success(if has("status") { changes } else { unsent })
                });
                return said.unwrap_or_else(|| CommandResult::failure(128, "not a repository"));
            }
            if call.executable == "/opt/kiwi" && has("hold") {
                return CommandResult::success("a-token-of-more-than-20-letters\n");
            }
            if call.executable == "/opt/kiwi" && has("release") {
                return CommandResult::success("");
            }
            if call.executable == "/opt/kiwi" && has("bind") {
                return now.no_seat.map_or_else(
                    || CommandResult::success(""),
                    |why| CommandResult::failure(1, why),
                );
            }
            if call.executable == "/opt/kiwi" {
                return CommandResult::success(now.seats.clone());
            }
            if !now.has_claude {
                return CommandResult::failure(127, "");
            }
            if has("--version") {
                return CommandResult::success(now.version);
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
                let mut all = if now.is_listed { vec![one] } else { Vec::new() };
                if now.copy_runs {
                    all.push(serde_json::json!({
                        "id": "c9f0f45b", "cwd": cwd, "kind": "background", "startedAt": 4, "pid": 4300,
                        "sessionId": "c9f0f45b-b982-4015-a022-6f47f914e5a1", "name": now.copy_name, "state": "done",
                    }));
                }
                return CommandResult::success(serde_json::Value::from(all).to_string());
            }
            if has("stop") && !now.can_stop {
                return CommandResult::failure(1, "não deu");
            }
            if has("rm") && !now.can_remove {
                return CommandResult::failure(1, "não deu");
            }
            if has("stop") {
                now.status = None;
                if now.last_words {
                    fs::write(&talk, "a\nadeus\n").unwrap();
                }
            } else if has("rm") {
                now.is_listed = false;
            } else if has("--resume") {
                if !now.is_folder_trusted {
                    return CommandResult::failure(1, "Workspace not trusted");
                }
                if !now.comes_back {
                    return CommandResult::failure(1, "não deu");
                }
                if now.comes_as_copy {
                    now.copy_runs = true;
                    return CommandResult::success("backgrounded · c9f0f45b\n");
                }
                if let Some(state) = &now.blocks {
                    fs::create_dir_all(state.join("x")).unwrap();
                }
                now.status = Some("idle");
                now.is_listed = true;
                return CommandResult::success(format!("backgrounded · {SHORT}\n"));
            }
            CommandResult::success("")
        }));
        let home = Home::at(place.0.join("projects"));
        let crossings = place.0.join("KiwiBridge").join("crossings");
        let arrivals = Arc::new(Arrivals::open(&crossings, home, 100).unwrap());
        let looks = AtomicU64::new(0);
        let room = agent.clone();
        let (process_stays, process_begun) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicU64::new(7)),
        );
        let (stays, begun) = (process_stays.clone(), process_begun.clone());
        let mover = Mover {
            arrivals: arrivals.clone(),
            look: Look {
                is_gone: Box::new(move |_| {
                    looks.fetch_add(1, Ordering::Relaxed) > 1 && !stays.load(Ordering::Relaxed)
                }),
                started: Box::new(move |_| Some(begun.load(Ordering::Relaxed).to_string())),
                free_bytes: Box::new(move |_| {
                    let is_full = room.lock().unwrap().says_no_room;
                    Some(if is_full { 10 } else { u64::MAX })
                }),
            },
            runner: runner.clone(),
        };
        let host = ClaudeHost::new(Computer::current(), Some("/opt/claude".to_owned()));
        let hands = CoreHands::with(
            Sessions::new(host, runner.clone()).with_accepter(Arc::new(SaysYes(agent.clone()))),
            Kiwi::new(Some("/opt/kiwi".to_owned()), runner.clone()),
            Box::new(|| Ok(None)),
            shelf(&place),
            false,
            Moves::ready(mover),
        );
        Self {
            place,
            agent,
            runner,
            hands,
            arrivals,
            process_stays,
            process_begun,
        }
    }

    pub(crate) fn agent(&self) -> MutexGuard<'_, Agent> {
        self.agent.lock().unwrap()
    }

    pub(crate) async fn give(&self, from: MachineId, crossing: CrossingId) -> Outcome {
        let giving = Moving::Give(Giving {
            kind: AgentKind::Claude,
            crossing,
            agent: AGENT.to_owned(),
            code: None,
            seat_stays: false,
        });
        let data = serde_json::to_string(&giving).unwrap();
        self.hands.act(from, Action::Move, &data, &|| true).await
    }

    pub(crate) async fn follow(&self, from: MachineId, following: &Following) -> Outcome {
        let data = serde_json::to_string(following).unwrap();
        self.hands.act(from, Action::Follow, &data, &|| true).await
    }

    pub(crate) async fn left(&self, digit: char) -> Total {
        match self.give(MAC, id(digit)).await {
            Outcome::Leaving(leaving) => leaving.total,
            other => panic!("{other:?}"),
        }
    }

    pub(crate) async fn say(&self) -> Outcome {
        let data = serde_json::json!({"agent": AGENT, "text": "oi"}).to_string();
        self.hands.act(MAC, Action::Message, &data, &|| true).await
    }

    pub(crate) fn did(&self, word: &str) -> usize {
        let calls = self.runner.calls();
        let has = |call: &&Call| call.arguments.iter().any(|argument| argument == word);
        calls.iter().filter(has).count()
    }

    pub(crate) fn started(&self, digit: char, since: u64) {
        let state = self
            .arrivals
            .ledger()
            .folder_of(&id(digit))
            .join("state.json");
        let mut known: serde_json::Value =
            serde_json::from_slice(&fs::read(&state).unwrap()).unwrap();
        known["since"] = since.into();
        fs::write(state, known.to_string()).unwrap();
    }

    pub(crate) fn phase(&self, digit: char) -> Option<Phase> {
        let known = self.arrivals.ledger().get(&id(digit)).unwrap();
        known.map(|known| known.phase)
    }
}

pub(crate) const fn not(why: Why) -> Outcome {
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
        kind: AgentKind::Claude,
        crossing: id('a'),
        agent: AGENT.to_owned(),
        code: None,
        seat_stays: false,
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
        ledger
            .paused(&id('a'), MAC, AGENT, stopped(Code::AllSent), 100)
            .unwrap();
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
async fn a_folder_busy_at_first_opens_later_and_finishes_what_was_left() {
    for (was_sent, resumes) in [(false, 1), (true, 0)] {
        let there = There::new();
        let ledger = there.arrivals.ledger();
        ledger
            .paused(&id('a'), MAC, AGENT, stopped(Code::AllSent), 100)
            .unwrap();
        if was_sent {
            let total = Total {
                bytes: 1,
                sha256: crate::order::Base64Bytes([1; 32]),
            };
            ledger.weighed(&id('a'), MAC, total).unwrap();
            ledger.sent(&id('a'), MAC, 100).unwrap();
        }
        there.agent().status = None;
        let folder = ledger.folder().to_owned();
        let There {
            place,
            agent,
            runner,
            hands,
            arrivals,
            ..
        } = there;
        let (projects, runs) = (place.0.join("projects"), runner.clone());
        let opens = move || {
            let arrivals = Arrivals::open(&folder, Home::at(projects.clone()), 200)?;
            Ok(Mover {
                arrivals: Arc::new(arrivals),
                look: Look {
                    is_gone: Box::new(|_| true),
                    started: Box::new(|_| None),
                    free_bytes: Box::new(|_| Some(u64::MAX)),
                },
                runner: runs.clone(),
            })
        };
        let host = ClaudeHost::new(Computer::current(), Some("/opt/claude".to_owned()));
        let late = CoreHands::with(
            Sessions::new(host, runner.clone()).with_accepter(Arc::new(SaysYes(agent))),
            Kiwi::new(Some("/opt/kiwi".to_owned()), runner.clone()),
            Box::new(|| Ok(None)),
            shelf(&place),
            false,
            Moves::opening(Box::new(opens)),
        );
        let resumed = || {
            let calls = runner.calls();
            let has = |call: &&Call| call.arguments.iter().any(|it| it == "--resume");
            calls.iter().filter(has).count()
        };
        let say = async || {
            let data = serde_json::json!({"agent": AGENT, "text": "oi"}).to_string();
            late.act(MAC, Action::Message, &data, &|| true).await
        };
        late.turn_on_what_never_left().await;
        for _ in 0..2 {
            assert_eq!(say().await, not(Why::CrossingsUnread));
            assert!(!late.sweep() && late.has_one_open() && resumed() == 0);
            tokio::time::sleep(Duration::from_secs(3)).await;
        }
        drop((hands, arrivals));
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert_ne!(say().await, not(Why::CrossingsUnread));
        assert!(late.sweep());
        assert_eq!((resumed(), late.has_one_open()), (resumes, was_sent));
    }
}

#[tokio::test(start_paused = true)]
async fn one_paused_halfway_is_turned_on_by_its_card_and_by_no_other() {
    let there = There::new();
    let ledger = there.arrivals.ledger();
    let paused = ledger.paused(&id('a'), MAC, AGENT, stopped(Code::AllSent), 100);
    paused.unwrap();
    there.agent().status = None;
    let stuck = there.hands.stuck().await.unwrap();
    assert_eq!((stuck.len(), stuck[0].may), (1, May::TurnOn));
    let closed = Err(Why::CrossingClosed);
    let on = |digit, may| {
        let (hands, id) = (&there.hands, id(digit));
        async move { hands.turn_on_here(&id, may).await }
    };
    assert_eq!(on('b', May::TurnOn).await, closed);
    assert_eq!(on('a', May::TurnOnAnyway).await, closed);
    assert_eq!(on('a', May::TurnOn).await, Ok(Followed::Back));
    assert!(there.hands.stuck().await.unwrap().is_empty());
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

#[tokio::test(start_paused = true)]
async fn it_never_comes_back_while_the_old_process_lives() {
    let there = There::new();
    there.process_stays.store(true, Ordering::Relaxed);
    assert_eq!(there.give(MAC, id('a')).await, not(Why::DidNotLeave));
    tokio::time::sleep(LOOK_AGAIN * 4).await;
    there.hands.turn_on_what_never_left().await;
    assert_eq!(
        (there.did("--resume"), there.phase('a')),
        (0, Some(Phase::Paused))
    );
    there.process_stays.store(false, Ordering::Relaxed);
    tokio::time::sleep(LOOK_AGAIN * 2).await;
    assert_eq!(
        (there.did("--resume"), there.phase('a')),
        (1, Some(Phase::Back))
    );
}

#[tokio::test(start_paused = true)]
async fn another_process_with_the_same_number_does_not_hold_it() {
    let there = There::new();
    there.process_stays.store(true, Ordering::Relaxed);
    assert_eq!(there.give(MAC, id('a')).await, not(Why::DidNotLeave));
    there.process_begun.store(8, Ordering::Relaxed);
    tokio::time::sleep(LOOK_AGAIN * 2).await;
    assert_eq!(
        (there.did("--resume"), there.phase('a')),
        (1, Some(Phase::Back))
    );
}

#[tokio::test(start_paused = true)]
async fn a_copy_that_opens_instead_is_stopped() {
    let there = There::new();
    there.left('a').await;
    there.agent().comes_as_copy = true;
    let back = Following::Back { crossing: id('a') };
    let told = there.follow(MAC, &back).await;
    assert_eq!(told, Outcome::Followed(Followed::BackAsleep));
    assert_eq!((there.did("stop"), there.did("c9f0f45b")), (2, 1));
}

#[tokio::test(start_paused = true)]
async fn the_last_piece_is_kept_when_the_agent_or_its_talk_moved_on() {
    let there = There::new();
    let total = there.left('a').await;
    let piece = there.hands.piece(MAC, &id('a'), 0).await.unwrap();
    assert_eq!(piece.len() as u64, total.bytes);
    let of_another = there.hands.piece(OTHER, &id('a'), 0).await;
    assert_eq!(of_another, Err(Why::CrossingClosed));
    let past = there.hands.piece(MAC, &id('a'), total.bytes).await;
    assert_eq!(past, Err(Why::CrossingClosed));
    there.agent().status = Some("idle");
    let awake = there.hands.piece(MAC, &id('a'), 0).await;
    assert_eq!(awake, Err(Why::StillRunning));
    there.agent().status = None;
    fs::write(talk_of(&there.place), "a\nmais\n").unwrap();
    let changed = there.hands.piece(MAC, &id('a'), 0).await;
    assert_eq!(changed, Err(Why::TalkChanged));
}

#[tokio::test(start_paused = true)]
async fn one_that_left_and_is_awake_here_again_hears_messages() {
    let there = There::new();
    let total = there.left('a').await;
    let release = Following::Release {
        crossing: id('a'),
        total,
    };
    there.follow(MAC, &release).await;
    there.agent().is_listed = true;
    assert_eq!(there.say().await, not(Why::Moving));
    there.agent().status = Some("idle");
    assert_ne!(there.say().await, not(Why::Moving));
}

#[tokio::test(start_paused = true)]
async fn forgetting_the_computer_takes_the_package_and_leaves_the_agent_told() {
    let there = There::new();
    there.left('a').await;
    assert!(there.hands.change(MAC));
    assert!(there.arrivals.leaving_of(&id('a')).exists());
    assert!(there.hands.forget(MAC));
    assert!(!there.arrivals.leaving_of(&id('a')).exists());
    let Outcome::Agents(list) = there.hands.act(MAC, Action::Agents, "", &|| true).await else {
        panic!("no list");
    };
    assert!(list.agents[0].is_moving);
    assert_eq!(there.did("--resume"), 0);
}

#[tokio::test(start_paused = true)]
async fn back_waits_too_while_the_old_process_lives() {
    let there = There::new();
    there.process_stays.store(true, Ordering::Relaxed);
    assert_eq!(there.give(MAC, id('a')).await, not(Why::DidNotLeave));
    let back = Following::Back { crossing: id('a') };
    assert_eq!(there.follow(MAC, &back).await, not(Why::DidNotLeave));
    assert_eq!(there.did("--resume"), 0);
    there.process_stays.store(false, Ordering::Relaxed);
    let done = Outcome::Followed(Followed::Back);
    assert_eq!(there.follow(MAC, &back).await, done);
    assert_eq!(there.follow(MAC, &back).await, done);
    assert_eq!(there.did("--resume"), 1);
}

#[tokio::test(start_paused = true)]
async fn one_that_could_not_be_stopped_goes_on_untouched_and_hears_messages() {
    let there = There::new();
    there.agent().can_stop = false;
    there.process_stays.store(true, Ordering::Relaxed);
    assert_eq!(there.give(MAC, id('a')).await, not(Why::Failed));
    assert_eq!(
        (there.did("--resume"), there.phase('a')),
        (0, Some(Phase::Back))
    );
    assert_ne!(there.say().await, not(Why::Moving));
}

const fn stopped(code: Code) -> Stopped {
    Stopped {
        process: None,
        code,
        stood: None,
    }
}

async fn left_its_seat() -> (There, PathBuf) {
    let there = There::new();
    there.agent().seats = format!(
        r#"{{"version":1,"seats":[{{"channel":"docs","handle":"b1","session":"{AGENT}","running":true}}]}}"#
    );
    let giving = Moving::Give(Giving {
        kind: AgentKind::Claude,
        crossing: id('a'),
        agent: AGENT.to_owned(),
        code: None,
        seat_stays: true,
    });
    let data = serde_json::to_string(&giving).unwrap();
    let left = there.hands.act(MAC, Action::Move, &data, &|| true).await;
    assert!(matches!(left, Outcome::Leaving(_)), "{left:?}");
    there.agent().seats = NO_SEATS.to_owned();
    let ledger = there.arrivals.ledger().folder().to_owned();
    let kept = ledger.join(format!("seat-{AGENT}.json"));
    assert!(kept.is_file());
    let state = fs::read_to_string(ledger.join("a".repeat(32)).join("state.json"));
    assert!(!state.unwrap().contains("a-token-of"));
    assert_eq!((there.did("hold"), there.did("bind")), (1, 0));
    (there, kept)
}

#[tokio::test(start_paused = true)]
async fn the_seat_waits_here_and_comes_back_with_the_agent() {
    let (there, kept) = left_its_seat().await;
    let back = Following::Back { crossing: id('a') };
    there.follow(MAC, &back).await;
    assert_eq!((there.did("bind"), there.did("--resume")), (1, 1));
    assert!(!kept.exists());
}

#[tokio::test(start_paused = true)]
async fn a_seat_that_does_not_come_back_is_told_and_tried_every_minute() {
    let (there, kept) = left_its_seat().await;
    there.agent().no_seat = Some("não deu");
    there.hands.turn_on_what_never_left().await;
    assert!(there.hands.mute_here().await.is_empty());
    let back = Following::Back { crossing: id('a') };
    there.follow(MAC, &back).await;
    let mute = there.hands.mute_here().await;
    assert_eq!((mute.len(), &*mute[0].channel), (1, "docs"));
    tokio::time::sleep(std::time::Duration::from_secs(61)).await;
    assert!(kept.is_file() && there.did("bind") >= 2);
    there.agent().no_seat = None;
    tokio::time::sleep(std::time::Duration::from_secs(61)).await;
    assert!(!kept.exists());
    assert!(there.hands.mute_here().await.is_empty());
}

#[tokio::test(start_paused = true)]
async fn without_kiwi_the_token_stays() {
    let (there, kept) = left_its_seat().await;
    let without = Kiwi::new(None, there.runner.clone());
    let held = bridge_core::session_end::HeldSeat::kept("docs".into(), "b1".into(), "x".into());
    assert!(without.bind(&held, AGENT, "/work/docs").await.is_some());
    there.agent().seats = "?".to_owned();
    there.agent().no_seat = Some("não deu");
    let back = Following::Back { crossing: id('a') };
    there.follow(MAC, &back).await;
    assert!(kept.is_file());
}

#[tokio::test(start_paused = true)]
async fn while_the_agent_is_away_nothing_runs_for_its_seat() {
    let (there, kept) = left_its_seat().await;
    let known = there.arrivals.ledger().all_readable().unwrap();
    let gone = Following::Release {
        crossing: id('a'),
        total: known[0].total.unwrap(),
    };
    let released = there.follow(MAC, &gone).await;
    assert!(
        matches!(released, Outcome::Followed(Followed::Released { .. })),
        "{released:?}"
    );
    there.hands.turn_on_what_never_left().await;
    let before = there.runner.calls().len();
    tokio::time::sleep(std::time::Duration::from_secs(600)).await;
    assert!(there.hands.mute_here().await.is_empty());
    assert_eq!(there.runner.calls().len(), before);
    assert!(kept.is_file());
}

#[tokio::test(start_paused = true)]
async fn an_agent_with_a_new_seat_in_the_channel_frees_the_old_one() {
    let (there, kept) = left_its_seat().await;
    there.agent().no_seat = Some("não deu");
    let back = Following::Back { crossing: id('a') };
    there.follow(MAC, &back).await;
    assert!(kept.is_file());
    let binds = there.did("bind");
    there.agent().seats = format!(
        r#"{{"version":1,"seats":[{{"channel":"docs","handle":"b2","session":"{AGENT}","running":true}}]}}"#
    );
    there.hands.turn_on_what_never_left().await;
    assert_eq!((there.did("release"), there.did("bind")), (1, binds));
    assert!(!kept.exists());
}

#[tokio::test(start_paused = true)]
async fn a_token_the_kiwi_no_longer_knows_is_thrown_away() {
    let (there, kept) = left_its_seat().await;
    there.agent().no_seat = Some("kiwi: b1 in docs isn't held: kiwi seat hold first");
    let back = Following::Back { crossing: id('a') };
    there.follow(MAC, &back).await;
    assert_eq!(there.did("bind"), 1);
    assert!(!kept.exists());
}
