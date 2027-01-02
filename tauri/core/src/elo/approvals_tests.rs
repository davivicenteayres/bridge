use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::time::Instant;

use super::message::Message;
use super::*;
use crate::log::{Level, Note};

#[derive(Default)]
struct FakeHello {
    signed: Mutex<Vec<Vec<u8>>>,
    refuse: Option<SignFailure>,
}

impl Signer for FakeHello {
    fn sign(&self, text: &[u8]) -> Result<Vec<u8>, SignFailure> {
        if let Some(failure) = &self.refuse {
            return Err(failure.clone());
        }
        self.signed.lock().unwrap().push(text.to_vec());
        Ok(text.iter().rev().copied().collect())
    }
}

fn ask(within: Duration) -> ApprovalAsk {
    ApprovalAsk {
        action: "mac.park",
        agents: 2,
        what: "Desligar tudo no Mac".to_owned(),
        summary: vec!["Isto aqui o Mac diz.".to_owned()],
        confirms: Vec::new(),
        message: None,
        text: "kiwibridge-elo-action-v1\naction:mac.park\nnonce:abc\n".to_owned(),
        deadline: Instant::now() + within,
    }
}

async fn opened(approvals: &Approvals) -> ApprovalCard {
    let mut changes = approvals.changes();
    loop {
        if let Some(card) = approvals.card() {
            return card;
        }
        assert!(changes.changed().await);
    }
}

async fn closed(approvals: &Approvals) {
    let mut changes = approvals.changes();
    while approvals.card().is_some() {
        assert!(changes.changed().await);
    }
}

#[tokio::test]
async fn a_yes_signs_exactly_the_text_and_closes_the_card() {
    let hello = Arc::new(FakeHello::default());
    let approvals = Arc::new(Approvals::new(hello.clone()));
    let asking = tokio::spawn({
        let approvals = Arc::clone(&approvals);
        async move { approvals.approve(ask(Duration::from_secs(110))).await }
    });
    let card = opened(&approvals).await;
    assert_eq!(card.what, "Desligar tudo no Mac");
    assert_eq!(card.action, "mac.park");
    assert_eq!(card.summary, ["Isto aqui o Mac diz."]);
    assert!(!card.signing);
    assert!(card.seconds_left > 100);
    assert!(approvals.answer(card.id, true));
    let text = ask(Duration::ZERO).text.into_bytes();
    assert_eq!(
        asking.await.unwrap(),
        ApprovalAnswer::Signed {
            key: "windows-hello".to_owned(),
            signature: text.iter().rev().copied().collect(),
        }
    );
    assert_eq!(*hello.signed.lock().unwrap(), [text]);
    assert_eq!(approvals.card(), None);
}

#[tokio::test]
async fn a_no_is_a_refusal_and_never_reaches_the_hello() {
    let hello = Arc::new(FakeHello::default());
    let approvals = Arc::new(Approvals::new(hello.clone()));
    let asking = tokio::spawn({
        let approvals = Arc::clone(&approvals);
        async move { approvals.approve(ask(Duration::from_secs(110))).await }
    });
    let card = opened(&approvals).await;
    assert!(!approvals.answer(card.id + 1, true));
    assert!(approvals.answer(card.id, false));
    assert_eq!(asking.await.unwrap(), ApprovalAnswer::Refused);
    assert!(hello.signed.lock().unwrap().is_empty());
    assert_eq!(approvals.card(), None);
}

#[tokio::test]
async fn a_hello_that_fails_says_why() {
    let approvals = Arc::new(Approvals::new(Arc::new(FakeHello {
        refuse: Some(SignFailure::Canceled),
        ..FakeHello::default()
    })));
    let asking = tokio::spawn({
        let approvals = Arc::clone(&approvals);
        async move { approvals.approve(ask(Duration::from_secs(110))).await }
    });
    let card = opened(&approvals).await;
    approvals.answer(card.id, true);
    assert_eq!(
        asking.await.unwrap(),
        ApprovalAnswer::Failed(canceled().to_owned())
    );
    assert_eq!(approvals.card(), None);
}

#[tokio::test]
async fn a_hello_that_breaks_says_what_happened_naming_the_hello_once_and_that_nothing_changed() {
    let approvals = Arc::new(Approvals::new(Arc::new(FakeHello {
        refuse: Some(SignFailure::Failed(
            "está bloqueado por tentativas erradas".to_owned(),
        )),
        ..FakeHello::default()
    })));
    let asking = tokio::spawn({
        let approvals = Arc::clone(&approvals);
        async move { approvals.approve(ask(Duration::from_secs(110))).await }
    });
    let card = opened(&approvals).await;
    approvals.answer(card.id, true);
    assert_eq!(
        asking.await.unwrap(),
        ApprovalAnswer::Failed(
            "O Windows Hello está bloqueado por tentativas erradas: nada mudou no Mac.".to_owned()
        )
    );
}

#[test]
fn refusing_canceling_and_letting_it_expire_speak_the_same_way() {
    for text in [refused(), canceled(), expired(), busy(), stopped()] {
        assert!(text.ends_with(": nada mudou no Mac."), "{text}");
        assert!(text.matches("Windows Hello").count() <= 1, "{text}");
    }
    assert!(!refused().contains("Windows Hello"));
    for what_happened in [
        "não está configurado neste Windows",
        "não tem a chave da Bridge",
        "está bloqueado por tentativas erradas",
        "falhou (o dispositivo não respondeu)",
    ] {
        let text = SignFailure::Failed(what_happened.to_owned()).words();
        assert!(text.ends_with(": nada mudou no Mac."), "{text}");
        assert_eq!(text.matches("Windows Hello").count(), 1, "{text}");
    }
}

#[tokio::test]
async fn when_the_executor_gives_up_the_card_closes_and_a_late_yes_does_nothing() {
    let hello = Arc::new(FakeHello::default());
    let approvals = Arc::new(Approvals::new(hello.clone()));
    let asking = tokio::spawn({
        let approvals = Arc::clone(&approvals);
        async move { approvals.approve(ask(Duration::from_secs(110))).await }
    });
    let card = opened(&approvals).await;
    asking.abort();
    assert!(asking.await.unwrap_err().is_cancelled());
    closed(&approvals).await;
    assert!(!approvals.answer(card.id, true));
    assert!(hello.signed.lock().unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_card_closes_by_itself_at_the_deadline() {
    let approvals = Arc::new(Approvals::new(Arc::new(FakeHello::default())));
    let asking = tokio::spawn({
        let approvals = Arc::clone(&approvals);
        async move { approvals.approve(ask(Duration::from_secs(110))).await }
    });
    opened(&approvals).await;
    let started = Instant::now();
    assert_eq!(
        asking.await.unwrap(),
        ApprovalAnswer::Failed(expired().to_owned())
    );
    assert_eq!(started.elapsed(), Duration::from_secs(110));
    assert_eq!(approvals.card(), None);
}

#[tokio::test]
async fn only_one_card_at_a_time() {
    let approvals = Arc::new(Approvals::new(Arc::new(FakeHello::default())));
    let first = tokio::spawn({
        let approvals = Arc::clone(&approvals);
        async move { approvals.approve(ask(Duration::from_secs(110))).await }
    });
    let card = opened(&approvals).await;
    assert_eq!(
        approvals.approve(ask(Duration::from_secs(110))).await,
        ApprovalAnswer::Failed(busy().to_owned())
    );
    assert_eq!(approvals.card().map(|open| open.id), Some(card.id));
    approvals.answer(card.id, false);
    assert_eq!(first.await.unwrap(), ApprovalAnswer::Refused);
}

#[test]
fn the_screen_gets_the_card_in_camel_case() {
    let card = ApprovalCard {
        id: 3,
        action: "mac.park".to_owned(),
        what: "Desligar tudo no Mac".to_owned(),
        summary: vec![],
        confirms: Vec::new(),
        message: Some(Message::new("a\nb")),
        seconds_left: 90,
        signing: false,
    };
    assert_eq!(
        serde_json::to_string(&card).unwrap(),
        r#"{"id":3,"action":"mac.park","what":"Desligar tudo no Mac","summary":[],"confirms":[],"message":"a\nb","secondsLeft":90,"signing":false}"#
    );
}

type Lines = Arc<Mutex<Vec<(Level, String)>>>;

fn noted(hello: FakeHello) -> (Arc<Approvals>, Lines) {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let note: Note = Arc::new({
        let lines = Arc::clone(&lines);
        move |level, text: &str| lines.lock().unwrap().push((level, text.to_owned()))
    });
    (Arc::new(Approvals::noting(Arc::new(hello), note)), lines)
}

async fn answered(approvals: &Arc<Approvals>, yes: bool) -> ApprovalAnswer {
    let asking = tokio::spawn({
        let approvals = Arc::clone(approvals);
        async move { approvals.approve(ask(Duration::from_secs(110))).await }
    });
    let card = opened(approvals).await;
    approvals.answer(card.id, yes);
    asking.await.unwrap()
}

fn texts(lines: &Mutex<Vec<(Level, String)>>) -> Vec<String> {
    lines
        .lock()
        .unwrap()
        .iter()
        .map(|(_, text)| text.clone())
        .collect()
}

#[tokio::test]
async fn each_answer_leaves_the_request_and_one_line_of_what_the_hello_did() {
    let opened_line = "Aprovação pelo elo aberta: mac.park, 2 agentes.".to_owned();
    let cases = [
        (FakeHello::default(), true, HELLO_SIGNED_LINE),
        (FakeHello::default(), false, REFUSED_LINE),
        (
            FakeHello {
                refuse: Some(SignFailure::Canceled),
                ..FakeHello::default()
            },
            true,
            HELLO_CANCELED_LINE,
        ),
        (
            FakeHello {
                refuse: Some(SignFailure::Failed("status 7".to_owned())),
                ..FakeHello::default()
            },
            true,
            HELLO_FAILED_LINE,
        ),
    ];
    for (hello, yes, line) in cases {
        let (approvals, lines) = noted(hello);
        answered(&approvals, yes).await;
        assert_eq!(texts(&lines), [opened_line.clone(), line.to_owned()]);
    }
}

#[tokio::test]
async fn the_log_never_carries_what_the_card_shows_or_the_text_it_signs() {
    let (approvals, lines) = noted(FakeHello {
        refuse: Some(SignFailure::Failed("C:\\Users\\dev\\chave".to_owned())),
        ..FakeHello::default()
    });
    answered(&approvals, true).await;
    let all = texts(&lines).join("\n");
    for secret in [
        "Desligar tudo",
        "Isto aqui o Mac diz",
        "nonce",
        "kiwibridge-elo-action",
        "C:\\Users",
    ] {
        assert!(!all.contains(secret), "{secret} entrou no log: {all}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_deadline_and_a_busy_card_each_leave_their_line() {
    let (approvals, lines) = noted(FakeHello::default());
    let first = tokio::spawn({
        let approvals = Arc::clone(&approvals);
        async move { approvals.approve(ask(Duration::from_secs(110))).await }
    });
    opened(&approvals).await;
    approvals.approve(ask(Duration::from_secs(110))).await;
    first.await.unwrap();
    assert_eq!(
        texts(&lines),
        [
            "Aprovação pelo elo aberta: mac.park, 2 agentes.",
            "Aprovação pelo elo aberta: mac.park, 2 agentes.",
            BUSY_LINE,
            EXPIRED_LINE,
        ]
    );
}

#[test]
fn one_agent_is_singular() {
    assert_eq!(
        asked_line("crossing.toWindows", 1),
        "Aprovação pelo elo aberta: crossing.toWindows, 1 agente."
    );
    assert_eq!(
        asked_line("mac.resume", 0),
        "Aprovação pelo elo aberta: mac.resume, 0 agentes."
    );
}
