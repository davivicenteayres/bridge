use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::value::RawValue;

use super::*;

const SESSION: &str = "5af853de-38d0-483b-94c0-0f58eb87dc79";

struct FakeMac {
    announced: Vec<String>,
    summary: Vec<String>,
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
            summary: vec!["Trazer a sessão b1 pro Windows".to_owned()],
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
        Box::pin(std::future::ready(Ok(Challenge {
            nonce: "A".repeat(43),
            summary: self.summary.clone(),
            signed: vec!["mac:side-project-b1".to_owned()],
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
fn only_the_five_moves_exist_and_each_one_changes_the_mac() {
    let id = || SESSION.to_owned();
    let moves = [
        MacMove::ToWindows { session: id() },
        MacMove::ToMac { session: id() },
        MacMove::Stop { session: id() },
        MacMove::Park,
        MacMove::Resume,
    ];
    let actions: Vec<&str> = moves.iter().map(|kind| kind.command().action()).collect();
    assert_eq!(
        actions,
        [
            "crossing.toWindows",
            "crossing.toMac",
            "session.stop",
            "mac.park",
            "mac.resume"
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
    };
    mac.events = vec![
        step("esperando o turno de b1", 0),
        step("desligando as sessões", 1),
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
            "desligando as sessões",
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
                summary: vec!["Parar a sessão b2".to_owned()],
                signed: vec!["session:0f0f0f0f-1111-4222-8333-444455556666".to_owned()],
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
