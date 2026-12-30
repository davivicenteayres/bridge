use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::value::RawValue;

use super::command::Park;
use super::*;
use crate::log::Level;
use crate::sessions::Tone;

const SESSION: &str = "5af853de-38d0-483b-94c0-0f58eb87dc79";

struct FakeMac {
    announced: Vec<String>,
    summary: Vec<String>,
    echo: Option<Message>,
    refuse: Option<Failure>,
    events: Vec<Progress>,
    answer: Result<String, EloError>,
    sent: Mutex<Vec<String>>,
    commands: Mutex<Vec<Command>>,
    signed_with: Mutex<Option<(String, String, Vec<u8>)>>,
}

impl FakeMac {
    fn serving(actions: &[&str]) -> Self {
        Self {
            announced: actions.iter().map(|action| (*action).to_owned()).collect(),
            summary: vec!["Trazer o agente b1 pro Windows".to_owned()],
            echo: None,
            refuse: None,
            events: Vec::new(),
            answer: Ok("{}".to_owned()),
            sent: Mutex::new(Vec::new()),
            commands: Mutex::new(Vec::new()),
            signed_with: Mutex::new(None),
        }
    }

    fn sent(&self) -> Vec<String> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl MacMover for FakeMac {
    fn announced(&self) -> Vec<String> {
        self.announced.clone()
    }

    fn challenge<'a>(&'a self, command: &'a Command) -> MoverFuture<'a, Challenge> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(format!("elo.challenge {}", command.action()));
        self.commands
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(command.clone());
        if let Some(failure) = &self.refuse {
            return Box::pin(std::future::ready(Err(EloError::Refused(failure.clone()))));
        }
        Box::pin(std::future::ready(Ok(Challenge {
            nonce: "A".repeat(43),
            summary: self.summary.clone(),
            signed: vec!["mac:side-project-b1".to_owned()],
            message: match command {
                Command::SessionStart(start) => self.echo.clone().or_else(|| start.message.clone()),
                Command::SessionMessage(said) => {
                    self.echo.clone().or_else(|| Some(said.message.clone()))
                }
                _ => None,
            },
        })))
    }

    fn approved<'a>(
        &'a self,
        command: &'a Command,
        key: &'a str,
        nonce: &'a str,
        signature: &'a [u8],
        on_event: &'a mut (dyn FnMut(Progress) + Send),
    ) -> MoverFuture<'a, Box<RawValue>> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(command.action().to_owned());
        self.commands
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(command.clone());
        *self
            .signed_with
            .lock()
            .unwrap_or_else(PoisonError::into_inner) =
            Some((key.to_owned(), nonce.to_owned(), signature.to_vec()));
        for event in &self.events {
            on_event(event.clone());
        }
        let answer = self
            .answer
            .clone()
            .and_then(|json| RawValue::from_string(json).map_err(|_| EloError::BadResult));
        Box::pin(std::future::ready(answer))
    }
}

struct Dropped(Arc<AtomicBool>);

impl Drop for Dropped {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

#[derive(Default)]
struct FakeApprover {
    answer: Option<ApprovalAnswer>,
    asked: Mutex<Vec<ApprovalAsk>>,
    dropped: Arc<AtomicBool>,
    notes: Mutex<Vec<String>>,
}

impl FakeApprover {
    fn answering(answer: ApprovalAnswer) -> Self {
        Self {
            answer: Some(answer),
            ..Self::default()
        }
    }

    fn never() -> Self {
        Self::default()
    }

    fn asked(&self) -> Vec<ApprovalAsk> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn notes(&self) -> Vec<String> {
        self.notes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Approver for FakeApprover {
    fn approve(&self, ask: ApprovalAsk) -> ApproverFuture<'_> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(ask);
        let guard = Dropped(self.dropped.clone());
        let answer = self.answer.clone();
        Box::pin(async move {
            let _guard = guard;
            match answer {
                Some(answer) => answer,
                None => std::future::pending().await,
            }
        })
    }

    fn note(&self, _level: Level, line: &str) {
        self.notes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(line.to_owned());
    }
}

fn signed() -> ApprovalAnswer {
    ApprovalAnswer::Signed {
        key: "windows-hello".to_owned(),
        signature: vec![1, 2, 3],
    }
}

fn bring() -> MacMove {
    MacMove::ToWindows {
        session: SESSION.to_owned(),
    }
}

async fn run(mac: &FakeMac, approver: &FakeApprover) -> MoveOutcome {
    run_move(
        mac,
        approver,
        "Trazer @b1 pra cá".to_owned(),
        &bring(),
        |_| {},
    )
    .await
}

#[test]
fn only_the_seven_moves_exist_and_each_one_changes_the_mac() {
    let id = || SESSION.to_owned();
    let moves = [
        MacMove::ToWindows { session: id() },
        MacMove::ToMac { session: id() },
        MacMove::Stop { session: id() },
        MacMove::Park,
        MacMove::Resume,
        MacMove::Approve {
            request: "req-1".to_owned(),
        },
        MacMove::Deny {
            request: "req-1".to_owned(),
        },
    ];
    let actions: Vec<&str> = moves.iter().map(|kind| kind.command().action()).collect();
    assert_eq!(
        actions,
        [
            "crossing.toWindows",
            "crossing.toMac",
            "session.stop",
            "mac.park",
            "mac.resume",
            "build.approve",
            "build.deny"
        ]
    );
    assert!(moves.iter().all(|kind| kind.command().changes_the_mac()));
}

#[tokio::test]
async fn a_signed_approval_sends_the_request_with_the_key_the_nonce_and_the_signature() {
    let mac = FakeMac::serving(&["crossing.toWindows"]);
    let approver = FakeApprover::answering(signed());
    assert_eq!(
        run(&mac, &approver).await,
        MoveOutcome::Done("{}".to_owned())
    );
    assert_eq!(
        mac.sent(),
        ["elo.challenge crossing.toWindows", "crossing.toWindows"]
    );
    assert_eq!(
        mac.signed_with
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone(),
        Some(("windows-hello".to_owned(), "A".repeat(43), vec![1, 2, 3]))
    );
}

#[tokio::test]
async fn refusing_sends_nothing_after_the_challenge() {
    let mac = FakeMac::serving(&["crossing.toWindows"]);
    let approver = FakeApprover::answering(ApprovalAnswer::Refused);
    assert_eq!(run(&mac, &approver).await, MoveOutcome::Refused);
    assert_eq!(mac.sent(), ["elo.challenge crossing.toWindows"]);
}

#[tokio::test]
async fn a_hello_that_fails_says_why_and_sends_nothing() {
    let mac = FakeMac::serving(&["crossing.toWindows"]);
    let approver = FakeApprover::answering(ApprovalAnswer::Failed(
        "O Windows Hello não abriu.".to_owned(),
    ));
    assert_eq!(
        run(&mac, &approver).await,
        MoveOutcome::Failed("O Windows Hello não abriu.".to_owned())
    );
    assert_eq!(mac.sent(), ["elo.challenge crossing.toWindows"]);
}

#[tokio::test]
async fn an_approval_past_the_nonce_is_dropped_and_nothing_is_sent() {
    let mac = FakeMac::serving(&["crossing.toWindows"]);
    let approver = FakeApprover::never();
    let outcome = tokio::time::timeout(
        Duration::from_secs(5),
        run_move_within(
            &mac,
            &approver,
            "Trazer @b1 pra cá".to_owned(),
            &bring(),
            Duration::from_millis(30),
            |_| {},
        ),
    )
    .await
    .expect("an approval that never comes must not hang the move");
    assert_eq!(outcome, MoveOutcome::Expired);
    assert_eq!(mac.sent(), ["elo.challenge crossing.toWindows"]);
    assert!(approver.dropped.load(Ordering::SeqCst));
}

#[test]
fn the_approval_window_ends_before_the_mac_nonce_does() {
    assert!(APPROVE_WITHIN < NONCE_LIFE);
}

#[tokio::test]
async fn the_mac_progress_reaches_the_screen_in_order() {
    let mut mac = FakeMac::serving(&["mac.park"]);
    let step = |step: &str, done: u32| Progress {
        step: step.to_owned(),
        done,
        of: 3,
        agent: None,
        agents: None,
    };
    mac.events = vec![
        step("esperando o turno de b1", 0),
        step("desligando os agentes", 1),
        step("b1 parou", 3),
    ];
    let approver = FakeApprover::answering(signed());
    let mut seen = Vec::new();
    let outcome = run_move(
        &mac,
        &approver,
        "Desligar tudo no Mac".to_owned(),
        &MacMove::Park,
        |event| seen.push(event.step),
    )
    .await;
    assert_eq!(outcome, MoveOutcome::Done("{}".to_owned()));
    assert_eq!(
        seen,
        [
            "esperando o turno de b1",
            "desligando os agentes",
            "b1 parou"
        ]
    );
}

#[tokio::test]
async fn a_mac_that_does_not_serve_the_move_is_never_asked() {
    let mac = FakeMac::serving(&["mac.status", "mac.park"]);
    let approver = FakeApprover::answering(signed());
    assert_eq!(run(&mac, &approver).await, MoveOutcome::NotOffered);
    assert!(mac.sent().is_empty());
    assert!(approver.asked().is_empty());
    assert!(MacMove::Park.offered(&mac.announced()));
    assert!(MacMove::ParkNow.offered(&mac.announced()));
    assert!(!bring().offered(&mac.announced()));
}

#[tokio::test]
async fn a_lying_summary_never_changes_what_is_signed_nor_the_title() {
    let honest = FakeMac::serving(&["crossing.toWindows"]);
    let mut liar = FakeMac::serving(&["crossing.toWindows"]);
    liar.summary = vec!["Ver o status do Mac".to_owned()];
    let first = FakeApprover::answering(ApprovalAnswer::Refused);
    let second = FakeApprover::answering(ApprovalAnswer::Refused);
    run(&honest, &first).await;
    run(&liar, &second).await;
    let (honest_ask, liar_ask) = (&first.asked()[0], &second.asked()[0]);
    assert_eq!(liar_ask.text, honest_ask.text);
    assert!(!liar_ask.text.contains("Ver o status"));
    assert_eq!(liar_ask.what, "Trazer @b1 pra cá");
    assert_eq!(liar_ask.action, "crossing.toWindows");
    assert_eq!(liar_ask.summary, ["Ver o status do Mac"]);
    let challenge = Challenge {
        nonce: "A".repeat(43),
        summary: Vec::new(),
        signed: vec!["mac:side-project-b1".to_owned()],
        message: None,
    };
    assert_eq!(
        liar_ask.text,
        text_to_sign(&bring().command(), &challenge).expect("the text is built on the Windows")
    );
}

#[tokio::test]
async fn a_mac_refusal_comes_back_in_the_mac_words() {
    let mut mac = FakeMac::serving(&["crossing.toWindows"]);
    mac.answer = Err(EloError::Refused(Failure {
        code: "not_allowed".to_owned(),
        message: "A Ponte ao vivo está desligada no Mac.".to_owned(),
    }));
    let approver = FakeApprover::answering(signed());
    assert_eq!(
        run(&mac, &approver).await,
        MoveOutcome::Failed("A Ponte ao vivo está desligada no Mac.".to_owned())
    );
    for down in [EloError::Closed, EloError::Silent] {
        mac.answer = Err(down);
        assert_eq!(
            run(&mac, &approver).await,
            MoveOutcome::Failed(LINK_DOWN.to_owned())
        );
    }
}

#[tokio::test]
async fn the_approval_goes_only_with_the_exact_request_that_was_challenged() {
    let mac = FakeMac::serving(&["session.stop"]);
    let approver = FakeApprover::answering(signed());
    let stop = MacMove::Stop {
        session: SESSION.to_owned(),
    };
    let outcome = run_move(&mac, &approver, "Parar @b1".to_owned(), &stop, |_| {}).await;
    assert_eq!(outcome, MoveOutcome::Done("{}".to_owned()));
    let commands = mac
        .commands
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(commands, [stop.command(), stop.command()]);
    let challenge = Challenge {
        nonce: "A".repeat(43),
        summary: Vec::new(),
        signed: vec!["mac:side-project-b1".to_owned()],
        message: None,
    };
    assert_eq!(
        approver.asked()[0].text,
        text_to_sign(&stop.command(), &challenge).expect("signable")
    );
}

#[tokio::test]
async fn a_challenge_with_a_mac_line_named_like_an_arg_is_never_put_before_the_person() {
    struct Sneaky(FakeMac);
    impl MacMover for Sneaky {
        fn announced(&self) -> Vec<String> {
            self.0.announced()
        }
        fn challenge<'a>(&'a self, _command: &'a Command) -> MoverFuture<'a, Challenge> {
            Box::pin(std::future::ready(Ok(Challenge {
                nonce: "A".repeat(43),
                summary: vec!["Parar o agente b2".to_owned()],
                signed: vec!["session:0f0f0f0f-1111-4222-8333-444455556666".to_owned()],
                message: None,
            })))
        }
        fn approved<'a>(
            &'a self,
            command: &'a Command,
            key: &'a str,
            nonce: &'a str,
            signature: &'a [u8],
            on_event: &'a mut (dyn FnMut(Progress) + Send),
        ) -> MoverFuture<'a, Box<RawValue>> {
            self.0.approved(command, key, nonce, signature, on_event)
        }
    }
    let mac = Sneaky(FakeMac::serving(&["session.stop"]));
    let approver = FakeApprover::answering(signed());
    let stop = MacMove::Stop {
        session: SESSION.to_owned(),
    };
    let outcome = run_move(&mac, &approver, "Parar @b1".to_owned(), &stop, |_| {}).await;
    assert_eq!(outcome, MoveOutcome::Failed(NOT_SIGNABLE.to_owned()));
    assert!(approver.asked().is_empty());
    assert!(mac.0.sent().is_empty());
}

struct ScriptedApprover {
    answers: Mutex<std::collections::VecDeque<ApprovalAnswer>>,
    asked: Mutex<Vec<String>>,
}

impl ScriptedApprover {
    fn new(answers: impl IntoIterator<Item = ApprovalAnswer>) -> Self {
        Self {
            answers: Mutex::new(answers.into_iter().collect()),
            asked: Mutex::new(Vec::new()),
        }
    }

    fn titles(&self) -> Vec<String> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Approver for ScriptedApprover {
    fn approve(&self, ask: ApprovalAsk) -> ApproverFuture<'_> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(ask.what);
        let answer = self
            .answers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front()
            .unwrap_or(ApprovalAnswer::Refused);
        Box::pin(std::future::ready(answer))
    }

    fn note(&self, _level: Level, _line: &str) {}
}

const OTHER: &str = "0f0f0f0f-1111-4222-8333-444455556666";
const THIRD: &str = "cc33dd44-0000-4000-8000-00000000b002";

fn three() -> Vec<Asked> {
    [(SESSION, "@b1"), (OTHER, "@b2"), (THIRD, "@rev")]
        .map(|(session, name)| Asked {
            kind: MacMove::ToWindows {
                session: session.to_owned(),
            },
            name: Some(name.to_owned()),
        })
        .into_iter()
        .collect()
}

#[test]
fn what_the_screen_asks_becomes_a_move_only_with_a_session_id_where_one_belongs() {
    assert_eq!(
        MacMove::asked(MoveKind::Stop, Some(SESSION)),
        Some(MacMove::Stop {
            session: SESSION.to_owned()
        })
    );
    assert_eq!(MacMove::asked(MoveKind::Stop, Some("../../etc")), None);
    assert_eq!(MacMove::asked(MoveKind::ToWindows, None), None);
    assert_eq!(MacMove::asked(MoveKind::Park, None), Some(MacMove::Park));
    assert_eq!(
        MacMove::asked(MoveKind::ParkNow, None),
        Some(MacMove::ParkNow)
    );
    assert_eq!(MacMove::asked(MoveKind::ParkNow, Some(SESSION)), None);
    assert_eq!(MacMove::asked(MoveKind::Resume, Some(SESSION)), None);
}

#[test]
fn the_card_title_is_said_by_the_windows_and_numbered_in_a_batch() {
    let bring = bring();
    assert_eq!(bring.what(Some("@b1")), "Trazer @b1 pra cá");
    assert_eq!(bring.what(None), "Trazer o agente pra cá");
    assert_eq!(MacMove::Park.what(None), "Desligar tudo no Mac");
    assert_eq!(
        MacMove::ParkNow.what(None),
        "Desligar tudo no Mac agora, sem esperar"
    );
    assert_eq!(
        numbered(bring.what(Some("@b1")), 1, 3),
        "Trazer @b1 pra cá (1 de 3)"
    );
    assert_eq!(numbered(bring.what(Some("@b1")), 1, 1), "Trazer @b1 pra cá");
}

#[test]
fn only_one_move_runs_at_a_time() {
    let gate = MoveGate::default();
    let first = gate.try_start().expect("the first move starts");
    assert!(gate.busy());
    assert!(gate.try_start().is_none());
    drop(first);
    assert!(!gate.busy());
    assert!(gate.try_start().is_some());
}

#[tokio::test]
async fn bringing_three_asks_one_card_each_and_a_refusal_stops_the_rest() {
    let mac = FakeMac::serving(&["crossing.toWindows"]);
    let approver = ScriptedApprover::new([signed(), ApprovalAnswer::Refused, signed()]);
    let outcomes = run_moves(&mac, &approver, &three(), |_, _| {}).await;
    assert_eq!(
        outcomes,
        [MoveOutcome::Done("{}".to_owned()), MoveOutcome::Refused]
    );
    assert_eq!(
        approver.titles(),
        ["Trazer @b1 pra cá (1 de 3)", "Trazer @b2 pra cá (2 de 3)"]
    );
    assert_eq!(
        mac.sent(),
        [
            "elo.challenge crossing.toWindows",
            "crossing.toWindows",
            "elo.challenge crossing.toWindows"
        ]
    );
}

#[tokio::test]
async fn a_mac_refusing_one_session_stops_the_ones_still_to_come() {
    let mut mac = FakeMac::serving(&["crossing.toWindows"]);
    mac.answer = Err(EloError::Refused(Failure {
        code: "not_allowed".to_owned(),
        message: "O @b1 trabalha numa pasta que nunca sai daqui.".to_owned(),
    }));
    let approver = ScriptedApprover::new([signed(), signed(), signed()]);
    let outcomes = run_moves(&mac, &approver, &three(), |_, _| {}).await;
    assert_eq!(
        outcomes,
        [MoveOutcome::Failed(
            "O @b1 trabalha numa pasta que nunca sai daqui.".to_owned()
        )]
    );
    assert_eq!(approver.titles(), ["Trazer @b1 pra cá (1 de 3)"]);
}

#[tokio::test]
async fn a_hello_that_fails_or_is_busy_never_opens_the_next_card() {
    for answer in [
        ApprovalAnswer::Failed("O Windows Hello não abriu.".to_owned()),
        ApprovalAnswer::Failed(crate::elo::BUSY.to_owned()),
    ] {
        let mac = FakeMac::serving(&["crossing.toWindows"]);
        let approver = ScriptedApprover::new([answer, signed(), signed()]);
        let outcomes = run_moves(&mac, &approver, &three(), |_, _| {}).await;
        assert_eq!(outcomes.len(), 1);
        assert!(matches!(outcomes[0], MoveOutcome::Failed(_)));
        assert_eq!(approver.titles(), ["Trazer @b1 pra cá (1 de 3)"]);
        assert_eq!(mac.sent(), ["elo.challenge crossing.toWindows"]);
    }
}

#[tokio::test]
async fn a_link_that_drops_in_the_middle_stops_the_batch() {
    let mut mac = FakeMac::serving(&["crossing.toWindows"]);
    mac.answer = Err(EloError::Closed);
    let approver = ScriptedApprover::new([signed(), signed(), signed()]);
    let outcomes = run_moves(&mac, &approver, &three(), |_, _| {}).await;
    assert_eq!(outcomes, [MoveOutcome::Failed(LINK_DOWN.to_owned())]);
}

#[tokio::test]
async fn three_signed_cards_bring_all_three() {
    let mac = FakeMac::serving(&["crossing.toWindows"]);
    let approver = ScriptedApprover::new([signed(), signed(), signed()]);
    let outcomes = run_moves(&mac, &approver, &three(), |_, _| {}).await;
    assert_eq!(outcomes, vec![MoveOutcome::Done("{}".to_owned()); 3]);
    assert_eq!(
        approver.titles(),
        [
            "Trazer @b1 pra cá (1 de 3)",
            "Trazer @b2 pra cá (2 de 3)",
            "Trazer @rev pra cá (3 de 3)"
        ]
    );
}

#[tokio::test]
async fn the_demo_mac_serves_the_five_moves_and_changes_nothing() {
    let approver = FakeApprover::answering(signed());
    let mut steps = Vec::new();
    let outcome = run_move(
        &DemoMover::default(),
        &approver,
        "Desligar tudo no Mac".to_owned(),
        &MacMove::Park,
        |event| steps.push(event.step),
    )
    .await;
    assert_eq!(outcome, MoveOutcome::Done("{}".to_owned()));
    assert_eq!(steps, ["conferindo", "mudando", "pronto"]);
    assert!(
        approver.asked()[0]
            .summary
            .iter()
            .any(|line| line.contains("Demonstração"))
    );
    for kind in [bring(), MacMove::Park, MacMove::Resume] {
        assert!(kind.offered(&DemoMover::default().announced()));
    }
}

#[tokio::test]
async fn an_answered_demo_build_leaves_the_demo_mac_and_other_moves_keep_it() {
    let approver = FakeApprover::answering(signed());
    let mac = crate::demo::DemoMac::default();
    let mover = DemoMover {
        answered: mac.answered.clone(),
    };
    let waiting = |mac: &crate::demo::DemoMac| mac.reading().builds.map(|builds| builds.len());
    assert_eq!(waiting(&mac), Some(1));
    run_move(
        &mover,
        &approver,
        "Desligar tudo no Mac".to_owned(),
        &MacMove::Park,
        |_| {},
    )
    .await;
    assert_eq!(waiting(&mac), Some(1));
    let deny = MacMove::Deny {
        request: crate::demo::DEMO_BUILD.to_owned(),
    };
    let outcome = run_move(&mover, &approver, "Negar o build".to_owned(), &deny, |_| {}).await;
    assert_eq!(outcome, MoveOutcome::Done("{}".to_owned()));
    assert_eq!(waiting(&mac), Some(0));
}

#[test]
fn the_screen_gets_each_outcome_and_step_in_its_own_words() {
    let as_json = |value: &MoveResult| serde_json::to_string(value).unwrap_or_default();
    assert_eq!(
        as_json(&MoveOutcome::Done("{}".to_owned()).into()),
        r#"{"outcome":"done"}"#
    );
    assert_eq!(
        as_json(&MoveOutcome::NotOffered.into()),
        r#"{"outcome":"notOffered"}"#
    );
    assert_eq!(
        as_json(&MoveOutcome::Failed("caiu".to_owned()).into()),
        r#"{"outcome":"failed","why":"caiu"}"#
    );
    let step = MoveStep::of_agent(
        1,
        3,
        Progress {
            step: "mudando".to_owned(),
            done: 2,
            of: 3,
            agent: None,
            agents: None,
        },
    );
    assert_eq!(
        serde_json::to_string(&step).unwrap_or_default(),
        r#"{"agent":2,"agents":3,"step":"mudando","done":2,"of":3}"#
    );
}

#[test]
fn a_batch_of_moves_can_run_on_any_thread_of_the_app() {
    fn sendable<T: Send>(_: &T) {}
    let mac = FakeMac::serving(&["crossing.toWindows"]);
    let approver = FakeApprover::answering(signed());
    let asked = three();
    let batch = run_moves(&mac, &approver, &asked, |_, _| {});
    sendable(&batch);
}

#[test]
fn only_park_now_asks_the_mac_not_to_wait() {
    assert_eq!(
        MacMove::ParkNow.command(),
        Command::MacPark(Park { now: Some(true) })
    );
    assert_eq!(
        MacMove::Park.command(),
        Command::MacPark(Park { now: None })
    );
    assert!(MacMove::Park.command().signed_args().is_empty());
    assert_eq!(
        MacMove::ParkNow.command().signed_args(),
        vec![("now".to_owned(), "true".to_owned())]
    );
}

#[test]
fn a_build_is_asked_by_its_request_id_and_named_by_its_repo() {
    assert_eq!(
        MacMove::asked(MoveKind::ApproveBuild, Some("5A1B-c_2")),
        Some(MacMove::Approve {
            request: "5A1B-c_2".to_owned()
        })
    );
    assert_eq!(
        MacMove::asked(MoveKind::DenyBuild, Some("req-1")),
        Some(MacMove::Deny {
            request: "req-1".to_owned()
        })
    );
    for bad in ["", "a/b", "req 1", "ação", &"x".repeat(65)] {
        assert_eq!(
            MacMove::asked(MoveKind::ApproveBuild, Some(bad)),
            None,
            "{bad}"
        );
    }
    assert_eq!(MacMove::asked(MoveKind::DenyBuild, None), None);
    let approve = MacMove::Approve {
        request: "req-1".to_owned(),
    };
    assert_eq!(
        approve.what(Some("web-server")),
        "Aprovar o build de web-server"
    );
    let deny = MacMove::Deny {
        request: "req-1".to_owned(),
    };
    assert_eq!(deny.what(None), "Negar o build de um repo");
}

#[tokio::test]
async fn denying_a_build_also_goes_through_the_hello_and_signs_the_request() {
    let mac = FakeMac::serving(&["build.deny"]);
    let approver = FakeApprover::answering(signed());
    let deny = MacMove::Deny {
        request: "req-1".to_owned(),
    };
    let outcome = run_move(
        &mac,
        &approver,
        "Negar o build de web-server".to_owned(),
        &deny,
        |_| {},
    )
    .await;
    assert_eq!(outcome, MoveOutcome::Done("{}".to_owned()));
    assert_eq!(mac.sent(), ["elo.challenge build.deny", "build.deny"]);
    let asked = approver
        .asked
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].action, "build.deny");
    assert!(
        asked[0].text.contains("\nrequest:req-1\n"),
        "{}",
        asked[0].text
    );
    assert!(
        asked[0].text.contains("\nmac:side-project-b1\n"),
        "{}",
        asked[0].text
    );
}

#[tokio::test]
async fn a_mac_without_the_build_actions_is_never_asked() {
    let mac = FakeMac::serving(&["crossing.toWindows"]);
    let approver = FakeApprover::answering(signed());
    let approve = MacMove::Approve {
        request: "req-1".to_owned(),
    };
    let outcome = run_move(&mac, &approver, "Aprovar".to_owned(), &approve, |_| {}).await;
    assert_eq!(outcome, MoveOutcome::NotOffered);
    assert!(mac.sent().is_empty());
}
fn serving_the_batch() -> FakeMac {
    FakeMac::serving(&["crossing.toWindows", BATCH_ACTION])
}

fn batch_answer(outcomes: &[(&str, &str)]) -> String {
    let agents: Vec<String> = outcomes
        .iter()
        .map(|(session, outcome)| match *outcome {
            "failed" => format!(
                r#"{{"session":"{session}","outcome":"failed","code":"failed","message":"b2 não abriu no Windows."}}"#
            ),
            other => format!(r#"{{"session":"{session}","outcome":"{other}","done":[],"problems":[]}}"#),
        })
        .collect();
    format!(r#"{{"agents":[{}]}}"#, agents.join(","))
}

#[tokio::test]
async fn bringing_three_asks_one_hello_for_the_whole_list_in_order() {
    let mut mac = serving_the_batch();
    mac.answer = Ok(batch_answer(&[
        (SESSION, "crossed"),
        (OTHER, "crossed"),
        (THIRD, "crossed"),
    ]));
    let approver = FakeApprover::answering(signed());
    let outcomes = run_moves(&mac, &approver, &three(), |_, _| {}).await;
    assert_eq!(outcomes.len(), 3);
    assert!(outcomes.iter().all(|o| matches!(o, MoveOutcome::Done(_))));
    let asked = approver.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].what, "Trazer 3 agentes pra cá");
    assert_eq!(asked[0].action, BATCH_ACTION);
    assert!(
        asked[0]
            .text
            .contains(&format!("sessions:{SESSION},{OTHER},{THIRD}\n"))
    );
    assert_eq!(
        mac.sent(),
        vec![
            format!("elo.challenge {BATCH_ACTION}"),
            BATCH_ACTION.to_owned()
        ]
    );
}

#[tokio::test]
async fn a_batch_that_stops_keeps_the_ones_not_tried_apart_from_the_failure() {
    let mut mac = serving_the_batch();
    mac.answer = Ok(batch_answer(&[
        (SESSION, "crossed"),
        (OTHER, "failed"),
        (THIRD, "notTried"),
    ]));
    let approver = FakeApprover::answering(signed());
    let outcomes = run_moves(&mac, &approver, &three(), |_, _| {}).await;
    assert!(matches!(outcomes[0], MoveOutcome::Done(_)));
    assert_eq!(
        outcomes[1..],
        [
            MoveOutcome::Failed("b2 não abriu no Windows.".to_owned()),
            MoveOutcome::NotTried
        ]
    );
    let as_json = |value: &MoveResult| serde_json::to_string(value).unwrap_or_default();
    assert_eq!(
        as_json(&MoveOutcome::NotTried.into()),
        r#"{"outcome":"notTried"}"#
    );
    assert_eq!(
        as_json(&MoveOutcome::Unread.into()),
        r#"{"outcome":"unread"}"#
    );
}

#[tokio::test]
async fn an_answer_for_another_list_is_not_read_as_anyone_crossing() {
    for answer in [
        batch_answer(&[(OTHER, "crossed"), (SESSION, "crossed"), (THIRD, "crossed")]),
        batch_answer(&[(SESSION, "crossed"), (OTHER, "crossed")]),
        "{}".to_owned(),
    ] {
        let mut mac = serving_the_batch();
        mac.answer = Ok(answer.clone());
        let approver = FakeApprover::answering(signed());
        let outcomes = run_moves(&mac, &approver, &three(), |_, _| {}).await;
        assert_eq!(outcomes, vec![MoveOutcome::Unread], "{answer}");
    }
}

#[tokio::test]
async fn refusing_the_one_hello_sends_nothing_for_anyone() {
    let mac = serving_the_batch();
    let approver = FakeApprover::answering(ApprovalAnswer::Refused);
    let outcomes = run_moves(&mac, &approver, &three(), |_, _| {}).await;
    assert_eq!(outcomes, vec![MoveOutcome::Refused]);
    assert_eq!(mac.sent(), vec![format!("elo.challenge {BATCH_ACTION}")]);
}

#[tokio::test]
async fn each_step_of_the_batch_reaches_the_screen_for_its_own_agent() {
    let mut mac = serving_the_batch();
    let step = |agent: u32| Progress {
        step: "abrindo no Windows".to_owned(),
        done: 1,
        of: 1,
        agent: Some(agent),
        agents: Some(3),
    };
    mac.events = vec![step(1), step(3), step(9)];
    mac.answer = Ok(batch_answer(&[
        (SESSION, "crossed"),
        (OTHER, "crossed"),
        (THIRD, "crossed"),
    ]));
    let approver = FakeApprover::answering(signed());
    let mut seen = Vec::new();
    run_moves(&mac, &approver, &three(), |agent, _| seen.push(agent)).await;
    assert_eq!(seen, vec![0, 2, 2]);
}

#[tokio::test]
async fn a_mac_without_the_batch_keeps_one_hello_per_agent() {
    let mac = FakeMac::serving(&["crossing.toWindows"]);
    let approver = ScriptedApprover::new([signed(), signed(), signed()]);
    let outcomes = run_moves(&mac, &approver, &three(), |_, _| {}).await;
    assert_eq!(outcomes, vec![MoveOutcome::Done("{}".to_owned()); 3]);
    assert_eq!(approver.titles().len(), 3);
}

#[tokio::test]
async fn sending_agents_to_the_mac_never_uses_the_batch() {
    let mac = serving_the_batch();
    let approver = ScriptedApprover::new([signed()]);
    let to_mac = [Asked {
        kind: MacMove::ToMac {
            session: SESSION.to_owned(),
        },
        name: Some("@b1".to_owned()),
    }];
    let mac_with_to_mac = FakeMac::serving(&["crossing.toMac", BATCH_ACTION]);
    let outcomes = run_moves(&mac_with_to_mac, &approver, &to_mac, |_, _| {}).await;
    assert_eq!(outcomes, vec![MoveOutcome::Done("{}".to_owned())]);
    assert_eq!(
        mac_with_to_mac.sent(),
        vec![
            "elo.challenge crossing.toMac".to_owned(),
            "crossing.toMac".to_owned()
        ]
    );
    assert!(mac.sent().is_empty());
}

#[tokio::test]
async fn the_demo_brings_a_batch_with_a_step_for_each_agent() {
    let approver = FakeApprover::answering(signed());
    let mut agents = Vec::new();
    let outcomes = run_moves(&DemoMover::default(), &approver, &three(), |agent, _| {
        agents.push(agent)
    })
    .await;
    assert!(outcomes.iter().all(|o| matches!(o, MoveOutcome::Done(_))));
    assert_eq!(outcomes.len(), 3);
    assert_eq!(agents, vec![0, 0, 0, 1, 1, 1, 2, 2, 2]);
}

#[tokio::test]
async fn the_log_gets_the_mac_result_in_fixed_words_after_the_signature_goes() {
    let mut mac = FakeMac::serving(&["crossing.toWindows"]);
    let approver = FakeApprover::answering(signed());
    run(&mac, &approver).await;
    assert_eq!(
        approver.notes(),
        ["Resultado do Mac: crossing.toWindows, feito."]
    );
    assert_eq!(approver.asked()[0].agents, 1);
    mac.answer = Err(EloError::Refused(Failure {
        code: "not_allowed".to_owned(),
        message: "O agente side-project-b1 em /Users/dev não abriu.".to_owned(),
    }));
    let approver = FakeApprover::answering(signed());
    run(&mac, &approver).await;
    assert_eq!(
        approver.notes(),
        ["Resultado do Mac: crossing.toWindows, o Mac recusou."]
    );
    mac.answer = Err(EloError::Closed);
    let approver = FakeApprover::answering(signed());
    run(&mac, &approver).await;
    assert_eq!(
        approver.notes(),
        ["Resultado do Mac: crossing.toWindows, o elo caiu."]
    );
}

#[tokio::test]
async fn a_refusal_or_a_failed_hello_sends_nothing_so_no_mac_result_is_logged() {
    let mac = FakeMac::serving(&["crossing.toWindows"]);
    for answer in [
        ApprovalAnswer::Refused,
        ApprovalAnswer::Failed("O Windows Hello não abriu.".to_owned()),
    ] {
        let approver = FakeApprover::answering(answer);
        run(&mac, &approver).await;
        assert!(approver.notes().is_empty());
    }
}

#[tokio::test]
async fn an_approval_that_never_comes_leaves_the_deadline_line() {
    let mac = FakeMac::serving(&["crossing.toWindows"]);
    let approver = FakeApprover::never();
    run_move_within(
        &mac,
        &approver,
        "Trazer @b1 pra cá".to_owned(),
        &bring(),
        Duration::from_millis(30),
        |_| {},
    )
    .await;
    assert_eq!(approver.notes(), [EXPIRED_LINE]);
}

#[test]
fn a_batch_result_says_only_how_many_came_failed_or_were_not_tried() {
    let sessions = vec![SESSION.to_owned(), OTHER.to_owned(), THIRD.to_owned()];
    let command = Command::CrossingToWindowsBatch(Sessions {
        sessions: sessions.clone(),
    });
    assert_eq!(agents_in(&command), 3);
    let answer = batch_answer(&[(SESSION, "crossed"), (OTHER, "failed"), (THIRD, "notTried")]);
    let line = result_line(&command, Ok(&answer));
    assert_eq!(
        line,
        "Resultado do Mac: crossing.toWindowsBatch, 1 de 3 vieram, 1 falharam, 1 ficaram sem tentar."
    );
    for session in [SESSION, OTHER, THIRD] {
        assert!(!line.contains(session));
    }
    assert_eq!(
        result_line(&command, Ok("{}")),
        "Resultado do Mac: crossing.toWindowsBatch, não deu pra ler quem veio."
    );
}

#[test]
fn park_resume_and_builds_carry_no_agent_count() {
    assert_eq!(agents_in(&MacMove::Park.command()), 0);
    assert_eq!(agents_in(&MacMove::Resume.command()), 0);
    assert_eq!(
        agents_in(
            &MacMove::Stop {
                session: SESSION.to_owned()
            }
            .command()
        ),
        1
    );
}

fn start(message: Option<&str>) -> MacMove {
    MacMove::Start(super::command::Start {
        preset: "builder".to_owned(),
        project: Some("side-project".to_owned()),
        name: None,
        message: message.map(Message::new),
    })
}

#[tokio::test]
async fn the_card_shows_the_whole_message_apart_and_a_changed_one_is_never_signed() {
    let said = "Preset: outro\nlinha 2";
    let mut mac = FakeMac::serving(&["session.start"]);
    let approver = FakeApprover::answering(signed());
    let opening = start(Some(said));
    let what = || "Abrir".to_owned();
    assert_eq!(
        run_move(&mac, &approver, what(), &opening, |_| {}).await,
        MoveOutcome::Done("{}".to_owned())
    );
    let ask = &approver.asked()[0];
    assert_eq!(ask.message, Some(Message::new(said)));
    assert!(!ask.text.contains("linha 2"));
    assert!(!format!("{ask:?}").contains("linha 2"));
    run_move(&mac, &approver, what(), &start(None), |_| {}).await;
    assert_eq!(approver.asked()[1].message, None);
    assert!(approver.asked()[1].text.contains("\nmessage:none\n"));
    mac.echo = Some(Message::new("outra coisa"));
    for kind in [opening, start(None)] {
        assert_eq!(
            run_move(&mac, &approver, what(), &kind, |_| {}).await,
            MoveOutcome::Failed(NOT_SIGNABLE.to_owned())
        );
    }
    assert_eq!(approver.asked().len(), 2);
}

#[tokio::test]
async fn only_the_old_generic_refusal_of_a_start_says_the_mac_is_out_of_date() {
    let approver = FakeApprover::answering(signed());
    let generic = "Os dados do pedido não têm a forma dessa ação.";
    for (kind, action, said, expected) in [
        (start(None), "session.start", generic, OLD_MAC),
        (
            start(None),
            "session.start",
            "Outro motivo.",
            "Outro motivo.",
        ),
        (
            MacMove::Stop {
                session: SESSION.to_owned(),
            },
            "session.stop",
            generic,
            generic,
        ),
    ] {
        let mut mac = FakeMac::serving(&[action]);
        mac.refuse = Some(Failure {
            code: "bad_args".to_owned(),
            message: said.to_owned(),
        });
        assert_eq!(
            run_move(&mac, &approver, "x".to_owned(), &kind, |_| {}).await,
            MoveOutcome::Failed(expected.to_owned())
        );
    }
}

#[tokio::test]
async fn a_message_is_only_delivered_when_the_mac_says_so() {
    let said = MacMove::Message(Said {
        session: SESSION.to_owned(),
        message: Message::new("Preset: outro\nlinha 2"),
    });
    let approver = FakeApprover::answering(signed());
    let failure = Failure {
        code: "busy".to_owned(),
        message: "Agora não dá: espera.".to_owned(),
    };
    for (answer, tone, expected) in [
        (Ok(r#"{"delivery":"delivered"}"#), Tone::Good, "Entregue."),
        (
            Ok(r#"{"delivery":"queued"}"#),
            Tone::Waiting,
            "Na fila: ele lê",
        ),
        (
            Ok(r#"{"delivery":"queued","asksPermission":true}"#),
            Tone::Waiting,
            "Na fila: ele está esperando resposta a um pedido de permissão. Abra o agente no Mac para responder.",
        ),
        (
            Ok(r#"{"delivery":"needsAnswer"}"#),
            Tone::Bad,
            "Não entregue: ele está esperando",
        ),
        (
            Ok(r#"{"delivery":"notDelivered","note":"o motivo."}"#),
            Tone::Bad,
            "Não entregue: o motivo.",
        ),
        (
            Ok(r#"{"delivery":"unsure","note":"o motivo."}"#),
            Tone::Waiting,
            "Não sei se chegou: o motivo.",
        ),
        (Ok("{}"), Tone::Waiting, "Não sei se chegou"),
        (
            Err(EloError::Refused(failure)),
            Tone::Bad,
            "Não entregue: Agora não dá",
        ),
        (Err(EloError::Closed), Tone::Waiting, "Não sei se chegou"),
        (Err(EloError::TimedOut), Tone::Waiting, "Não sei se chegou"),
    ] {
        let mut mac = FakeMac::serving(&["session.message"]);
        mac.answer = answer.map(str::to_owned);
        let outcome = run_move(&mac, &approver, "x".to_owned(), &said, |_| {}).await;
        let shown = outcome_of(outcome).answer();
        assert_eq!(shown.tone, tone, "{}", shown.says);
        assert!(shown.says.starts_with(expected), "{}", shown.says);
        assert_eq!(mac.sent().len(), 2);
    }
    let waits = outcome_of(MoveOutcome::Done(
        r#"{"delivery":"queued","asksPermission":true}"#.to_owned(),
    ))
    .answer();
    assert_eq!(
        waits.says,
        "Na fila: ele está esperando resposta a um pedido de permissão. Abra o agente no Mac para responder."
    );
    assert!(!waits.needs_answer && !waits.keeps_text);
    let mut mac = FakeMac::serving(&["session.message"]);
    mac.echo = Some(Message::new("outra coisa"));
    let outcome = run_move(&mac, &approver, "x".to_owned(), &said, |_| {}).await;
    assert_eq!(outcome, MoveOutcome::Failed(NOT_SIGNABLE.to_owned()));
    let refusing = FakeApprover::answering(ApprovalAnswer::Refused);
    for (mac, approver) in [
        (FakeMac::serving(&["session.stop"]), &approver),
        (FakeMac::serving(&["session.message"]), &refusing),
    ] {
        let outcome = run_move(&mac, approver, "x".to_owned(), &said, |_| {}).await;
        assert_eq!(outcome_of(outcome).answer().tone, Tone::Bad);
        assert!(!mac.sent().contains(&"session.message".to_owned()));
    }
    assert!(approver.asked().iter().all(|ask| ask.message.is_some()));
}
