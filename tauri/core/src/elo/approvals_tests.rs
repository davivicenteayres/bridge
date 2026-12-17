use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::time::Instant;

use super::*;

#[derive(Default)]
struct FakeHello {
    signed: Mutex<Vec<Vec<u8>>>,
    refuse: Option<&'static str>,
}

impl Signer for FakeHello {
    fn sign(&self, text: &[u8]) -> Result<Vec<u8>, String> {
        if let Some(why) = self.refuse {
            return Err(why.to_owned());
        }
        self.signed.lock().unwrap().push(text.to_vec());
        Ok(text.iter().rev().copied().collect())
    }
}

fn ask(within: Duration) -> ApprovalAsk {
    ApprovalAsk {
        action: "mac.park",
        what: "Desligar tudo no Mac".to_owned(),
        summary: vec!["Isto aqui o Mac diz.".to_owned()],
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
        refuse: Some("o pedido do Windows Hello foi cancelado"),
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
            "Não deu pra usar o Windows Hello: o pedido do Windows Hello foi cancelado.".to_owned()
        )
    );
    assert_eq!(approvals.card(), None);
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
        ApprovalAnswer::Failed(EXPIRED.to_owned())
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
        ApprovalAnswer::Failed(BUSY.to_owned())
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
        seconds_left: 90,
        signing: false,
    };
    assert_eq!(
        serde_json::to_string(&card).unwrap(),
        r#"{"id":3,"action":"mac.park","what":"Desligar tudo no Mac","summary":[],"secondsLeft":90,"signing":false}"#
    );
}
