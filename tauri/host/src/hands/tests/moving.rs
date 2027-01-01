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

pub(crate) struct Agent {
    pub(crate) status: Option<&'static str>,
    pub(crate) git: Option<(&'static str, &'static str)>,
    pub(crate) runs_git: bool,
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
    pub(crate) has_claude: bool,
    pub(crate) wakes_after: Option<usize>,
    pub(crate) removes: Option<PathBuf>,
    claude_calls: usize,
    pub(crate) is_folder_trusted: bool,
    pub(crate) asked_to_trust: usize,
}

impl Agent {
    pub(crate) fn wakes(&mut self) {
        (self.status, self.is_listed) = (Some("idle"), true);
    }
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
            has_claude: true,
            wakes_after: None,
            removes: None,
            claude_calls: 0,
            is_folder_trusted: true,
            asked_to_trust: 0,
        }));
        let there = Self::with(place, agent);
        there.saves(Some(&["--name", "x", "--model", "haiku"]), None);
        there
    }

    pub(crate) fn saves(&self, flags: Option<&[&str]>, worktree: Option<&str>) {
        let job = self.place.0.join(".claude/jobs").join(SHORT);
        fs::create_dir_all(&job).unwrap();
        let state = serde_json::json!({"respawnFlags": flags, "worktreePath": worktree});
        fs::write(job.join("state.json"), state.to_string()).unwrap();
    }

    fn claude_calls(&self) -> usize {
        self.agent().claude_calls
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
            now.claude_calls += 1;
            if now.wakes_after == Some(now.claude_calls - 1) && now.is_listed {
                now.status = Some("idle");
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
                if let Some(worktree) = now.removes.take() {
                    fs::remove_dir_all(worktree).unwrap();
                }
                now.status = None;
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
        let mut host = ClaudeHost::new(Computer::current(), Some("/opt/claude".to_owned()));
        host.home = Some(place.0.to_string_lossy().into_owned());
        let hands = CoreHands::with(
            Sessions::new(host, runner.clone()).with_accepter(Arc::new(SaysYes(agent.clone()))),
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
        self.says(digit, "since", since.into());
    }

    pub(crate) fn says(&self, digit: char, word: &str, value: serde_json::Value) {
        let state = self
            .arrivals
            .ledger()
            .folder_of(&id(digit))
            .join("state.json");
        let mut known: serde_json::Value =
            serde_json::from_slice(&fs::read(&state).unwrap()).unwrap();
        known[word] = value;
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
    assert_eq!((there.did("rm"), there.did("--resume")), (1, 1));
    there.left('b').await;
}

#[tokio::test(start_paused = true)]
async fn what_cannot_move_is_told_before_anything_stops() {
    let cases: [(Change<'_>, Why); 5] = [
        (&|agent| agent.status = Some("busy"), Why::Busy),
        (&|agent| agent.status = Some("waiting"), Why::NeedsAnswer),
        (&|agent| agent.status = None, Why::NotRunning),
        (
            &|agent| agent.git = Some((" M a.txt\n", "")),
            Why::CodeToSend,
        ),
        (&|agent| agent.git = Some(("", "abc123\n")), Why::CodeToSend),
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
            assert!(
                !late.sweep() && late.in_the_way(&BTreeSet::new()).is_one_unread && resumed() == 0
            );
            tokio::time::sleep(Duration::from_secs(3)).await;
        }
        drop((hands, arrivals));
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert_ne!(say().await, not(Why::CrossingsUnread));
        assert!(late.sweep());
        let is_held = late.may_start_over(None, &BTreeSet::new()).is_none();
        assert_eq!((resumed(), is_held), (resumes, was_sent));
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
    there.agent().wakes();
    assert_eq!(there.follow(MAC, &release).await, not(Why::StillRunning));
    there.agent().status = None;
    fs::write(talk_of(&there.place), "a\nmais\n").unwrap();
    assert_eq!(there.follow(MAC, &release).await, not(Why::TalkChanged));
    assert_eq!((there.did("rm"), there.phase('a')), (1, Some(Phase::Sent)));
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
    there.agent().wakes();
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

pub(super) const fn stopped(code: Code) -> Stopped {
    Stopped {
        process: None,
        code,
        stood: None,
    }
}

async fn come_back(there: &There) -> Outcome {
    let back = Following::Back { crossing: id('a') };
    there.follow(MAC, &back).await
}

fn resumed(there: &There) -> String {
    let calls = there.runner.calls().into_iter();
    let mut lines = calls.map(|call| call.arguments.join(" "));
    lines.find(|line| line.contains("--resume")).unwrap()
}

#[tokio::test(start_paused = true)]
async fn whoever_moves_leaves_the_list_at_once_and_comes_back_with_its_options() {
    let there = There::new();
    there.left('a').await;
    assert!(!there.agent().is_listed);
    assert_eq!((there.did("stop"), there.did("rm")), (1, 1));
    assert_eq!(come_back(&there).await, Outcome::Followed(Followed::Back));
    let line = resumed(&there);
    assert!(line.contains("--name docs-1 --model haiku"), "{line}");
}

#[tokio::test(start_paused = true)]
async fn a_bridge_that_closed_in_the_middle_still_knows_the_options() {
    let there = There::new();
    there.left('a').await;
    let there = there.reopen();
    assert_eq!(come_back(&there).await, Outcome::Followed(Followed::Back));
    assert!(resumed(&there).contains("--model haiku"));
}

#[tokio::test(start_paused = true)]
async fn whoever_has_options_the_bridge_does_not_know_stays_listed_until_it_arrived() {
    for flags in [None, Some(&["--add-dir", "/x"][..])] {
        let there = There::new();
        there.saves(flags, None);
        let total = there.left('a').await;
        assert_eq!((there.agent().is_listed, there.did("rm")), (true, 0));
        let release = Following::Release {
            crossing: id('a'),
            total,
        };
        let released = Followed::Released {
            still_listed: false,
        };
        let told = there.follow(MAC, &release).await;
        assert_eq!(told, Outcome::Followed(released));
        assert_eq!(there.did("rm"), 1);
    }
}

fn git(folder: &Path, words: &[&str]) -> String {
    let who = ["-c", "user.name=b1", "-c", "user.email=b1@example.com"];
    let mut git = std::process::Command::new("git");
    let done = git.current_dir(folder).args(who).args(words).output();
    let done = done.unwrap();
    assert!(done.status.success(), "{words:?}");
    String::from_utf8(done.stdout).unwrap()
}

#[tokio::test(start_paused = true)]
async fn whoever_works_in_a_claude_worktree_goes_and_returns_without_losing_it() {
    let there = There::new();
    let repo = there.place.0.join("repo");
    let worktree = repo.join(".claude/worktrees/b1");
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    fs::write(repo.join(".gitignore"), ".env\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "a"]);
    git(&repo, &["worktree", "add", "-q", ".claude/worktrees/b1"]);
    fs::write(worktree.join("work.txt"), "x").unwrap();
    git(&worktree, &["add", "work.txt"]);
    git(&worktree, &["commit", "-qm", "not sent"]);
    fs::write(worktree.join(".env"), "x").unwrap();
    fs::write(worktree.join("not-saved.txt"), "x").unwrap();
    there.place.with_choices();
    there.saves(Some(&["--model", "haiku"]), worktree.to_str());
    there.agent().removes = Some(worktree.clone());

    let total = there.left('a').await;
    assert_eq!(come_back(&there).await, Outcome::Followed(Followed::Back));
    assert_eq!(there.left('b').await, total);
    let release = Following::Release {
        crossing: id('b'),
        total,
    };
    let released = Followed::Released { still_listed: true };
    let told = there.follow(MAC, &release).await;
    assert_eq!(told, Outcome::Followed(released));

    let fits = Following::Fits {
        agent: AGENT.to_owned(),
        landing: super::receiving::landing(),
    };
    assert_eq!(there.follow(MAC, &fits).await, not(Why::WorktreeThere));
    let taking = Moving::Take(Taking {
        crossing: id('c'),
        agent: AGENT.to_owned(),
        total,
        landing: super::receiving::landing(),
    });
    let taking = serde_json::to_string(&taking).unwrap();
    let taken = there.hands.act(MAC, Action::Move, &taking, &|| true).await;
    assert_eq!(taken, not(Why::WorktreeThere));
    assert_eq!(there.phase('c'), None);

    assert_eq!(there.did("rm"), 0);
    for left in [".env", "not-saved.txt", "work.txt"] {
        assert!(worktree.join(left).exists(), "{left}");
    }
    assert!(git(&worktree, &["log", "--oneline"]).contains("not sent"));
}

#[tokio::test(start_paused = true)]
async fn one_that_another_program_wakes_is_stopped_again_and_never_awake_in_two_places() {
    let quiet = There::new();
    quiet.saves(None, None);
    quiet.left('a').await;
    let calls = quiet.claude_calls();
    for leaves_the_list in [true, false] {
        for call in 1..=calls {
            let there = There::new();
            if !leaves_the_list {
                there.saves(None, None);
            }
            there.agent().wakes_after = Some(call);
            let given = there.give(MAC, id('a')).await;
            let Outcome::Leaving(leaving) = given else {
                assert!(there.agent().status.is_some(), "{call}: {given:?}");
                continue;
            };
            let release = Following::Release {
                crossing: id('a'),
                total: leaving.total,
            };
            let told = there.follow(MAC, &release).await;
            let left = matches!(told, Outcome::Followed(Followed::Released { .. }));
            let is_awake = there.agent().status.is_some();
            assert!(!(left && is_awake), "{leaves_the_list} {call}: {told:?}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn one_woken_after_it_was_packed_is_not_released() {
    let there = There::new();
    there.saves(None, None);
    let total = there.left('a').await;
    there.agent().status = Some("idle");
    let release = Following::Release {
        crossing: id('a'),
        total,
    };
    assert_eq!(there.follow(MAC, &release).await, not(Why::StillRunning));
    assert_eq!(there.did("rm"), 0);
}
