use std::fs;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, PoisonError};

use serde_json::value::RawValue;

use super::{CLAUDE, Setup, build, two_sessions, words};
use crate::elo::{
    ApprovalAnswer, ApprovalAsk, Approver, ApproverFuture, Challenge, Command, EloError, Failure,
    MacMover, MoverFuture, Progress,
};
use crate::game_mode::{
    Asks, DayEnd, DayEndAgain, DayEndAsk, DayEndReach, GameMode, MacPart, MacSide, ModeEvent,
    end_the_day,
};
use crate::log::Level;

struct FakeMac {
    answer: Result<String, EloError>,
    sent: Mutex<Vec<String>>,
}

impl FakeMac {
    fn answering(answer: Result<&str, EloError>) -> Self {
        Self {
            answer: answer.map(str::to_owned),
            sent: Mutex::new(Vec::new()),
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
        vec!["mac.park".to_owned(), "mac.resume".to_owned()]
    }

    fn challenge<'a>(&'a self, _command: &'a Command) -> MoverFuture<'a, Challenge> {
        Box::pin(std::future::ready(Ok(Challenge {
            nonce: "A".repeat(43),
            summary: vec!["Desligar tudo no Mac".to_owned()],
            signed: Vec::new(),
            message: None,
        })))
    }

    fn approved<'a>(
        &'a self,
        command: &'a Command,
        _key: &'a str,
        _nonce: &'a str,
        _signature: &'a [u8],
        _on_event: &'a mut (dyn FnMut(Progress) + Send),
    ) -> MoverFuture<'a, Box<RawValue>> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(command.action().to_owned());
        let answer = self
            .answer
            .clone()
            .and_then(|json| RawValue::from_string(json).map_err(|_| EloError::BadResult));
        Box::pin(std::future::ready(answer))
    }
}

struct Hello(ApprovalAnswer);

impl Approver for Hello {
    fn approve(&self, _ask: ApprovalAsk) -> ApproverFuture<'_> {
        Box::pin(std::future::ready(self.0.clone()))
    }

    fn note(&self, _level: Level, _line: &str) {}
}

fn yes() -> Hello {
    Hello(ApprovalAnswer::Signed {
        key: "windows-hello".to_owned(),
        signature: vec![1, 2, 3],
    })
}

async fn day_end(setup: &Setup, mac: Option<(&FakeMac, &Hello)>, ask: DayEndAsk) -> DayEnd {
    let mac = mac.map_or(MacPart::Away, |(mover, hello)| MacPart::Asked(mover, hello));
    on_both(mac, Some(&setup.mode), ask).await
}

async fn on_both(mac: MacPart<'_>, game: Option<&GameMode>, ask: DayEndAsk) -> DayEnd {
    let events = Mutex::new(Vec::new());
    end_the_day(
        mac,
        game,
        ask,
        &AtomicBool::new(false),
        |_| {},
        &|event: ModeEvent| {
            events
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(event);
        },
    )
    .await
}

fn windows_untouched(setup: &Setup) -> bool {
    setup.runner.calls().is_empty() && !setup.store.exists()
}

fn stopped_on_windows(setup: &Setup) -> Vec<String> {
    words(&setup.runner.calls(), CLAUDE)
        .into_iter()
        .filter(|w| w.starts_with("stop"))
        .collect()
}

#[tokio::test]
async fn a_refused_hello_changes_nothing_on_either_side() {
    let setup = build(two_sessions(), true);
    let mac = FakeMac::answering(Ok("{}"));
    let end = day_end(
        &setup,
        Some((&mac, &Hello(ApprovalAnswer::Refused))),
        DayEndAsk::Park,
    )
    .await;
    assert_eq!(end.mac, MacSide::Refused);
    assert_eq!(end.windows, None);
    assert_eq!(
        end.message,
        "Você recusou o pedido. Nada mudou no Mac nem no Windows."
    );
    assert!(mac.sent().is_empty());
    assert!(windows_untouched(&setup));
}

#[tokio::test]
async fn the_mac_refusing_after_the_hello_changes_nothing_on_either_side() {
    let setup = build(two_sessions(), true);
    let mac = FakeMac::answering(Err(EloError::Refused(Failure {
        code: "not_allowed".to_owned(),
        message: "Falta a aprovação.".to_owned(),
    })));
    let end = day_end(&setup, Some((&mac, &yes())), DayEndAsk::Park).await;
    assert_eq!(mac.sent(), ["mac.park"]);
    assert_eq!(
        end.mac,
        MacSide::Failed {
            why: "Falta a aprovação.".to_owned()
        }
    );
    assert_eq!(end.windows, None);
    assert_eq!(
        end.message,
        "O Mac não desligou: Falta a aprovação. Nada mudou no Mac nem no Windows."
    );
    assert!(windows_untouched(&setup));
}

#[tokio::test]
async fn the_mac_accepts_then_the_windows_parks_too() {
    let setup = build(two_sessions(), true);
    let mac = FakeMac::answering(Ok(r#"{"done":["side-project-b1"],"problems":[]}"#));
    let end = day_end(&setup, Some((&mac, &yes())), DayEndAsk::ParkNow).await;
    assert_eq!(mac.sent(), ["mac.park"]);
    assert_eq!(
        end.mac,
        MacSide::Done {
            problems: Vec::new()
        }
    );
    assert_eq!(end.windows, Some(true));
    assert!(
        end.message
            .starts_with("O Mac desligou. O Windows está livre")
    );
    assert_eq!(stopped_on_windows(&setup).len(), 1);
}

#[tokio::test]
async fn the_mac_accepts_and_the_windows_fails_and_the_mac_is_not_undone()
-> Result<(), Box<dyn std::error::Error>> {
    let setup = build(two_sessions(), true);
    let parent = setup.store.path().parent().ok_or("sem pasta")?;
    fs::create_dir_all(parent)?;
    fs::write(setup.store.path(), "{")?;
    let mac = FakeMac::answering(Ok(r#"{"done":["side-project-b1"],"problems":[]}"#));
    let end = day_end(&setup, Some((&mac, &yes())), DayEndAsk::Park).await;
    assert_eq!(mac.sent(), ["mac.park"]);
    assert_eq!(end.windows, Some(false));
    assert!(
        end.message
            .starts_with("O Mac desligou. O Windows não ficou livre: Não consegui ler o diário"),
        "{}",
        end.message
    );
    assert!(end.message.ends_with("O \"Liberar\" continua à mão."));
    assert!(stopped_on_windows(&setup).is_empty());
    Ok(())
}

#[tokio::test]
async fn the_windows_parks_and_the_mac_has_a_problem_and_the_windows_is_not_undone() {
    let setup = build(two_sessions(), true);
    let mac = FakeMac::answering(Ok(
        r#"{"done":[],"problems":["notas: o turno não acabou a tempo"]}"#,
    ));
    let end = day_end(&setup, Some((&mac, &yes())), DayEndAsk::Park).await;
    assert_eq!(mac.sent(), ["mac.park"]);
    assert_eq!(
        end.mac,
        MacSide::Done {
            problems: vec!["notas: o turno não acabou a tempo".to_owned()]
        }
    );
    assert_eq!(end.windows, Some(true));
    assert!(
        end.message.starts_with(
            "O Mac desligou, mas com problema: notas: o turno não acabou a tempo. O Windows está livre"
        ),
        "{}",
        end.message
    );
    assert!(setup.store.exists());
    assert_eq!(stopped_on_windows(&setup).len(), 1);
}

#[tokio::test]
async fn with_the_mac_down_only_the_windows_parks_and_it_says_so() {
    let setup = build(two_sessions(), true);
    let end = day_end(&setup, None, DayEndAsk::Park).await;
    assert_eq!(end.mac, MacSide::Left);
    assert_eq!(end.windows, Some(true));
    assert!(end.message.starts_with("O Windows está livre"));
    assert!(
        end.message
            .ends_with("O Mac ficou como estava: o Mac não responde.")
    );
}

#[tokio::test]
async fn resuming_asks_the_mac_first_and_then_brings_the_windows_back() {
    let setup = build(two_sessions(), true);
    let mac = FakeMac::answering(Ok("{}"));
    let end = day_end(
        &setup,
        Some((&mac, &Hello(ApprovalAnswer::Refused))),
        DayEndAsk::Resume,
    )
    .await;
    assert_eq!(end.windows, None);
    assert!(mac.sent().is_empty());

    let end = day_end(&setup, Some((&mac, &yes())), DayEndAsk::Resume).await;
    assert_eq!(mac.sent(), ["mac.resume"]);
    assert_eq!(end.windows, Some(true));
    assert_eq!(end.message, "O Mac religou. O Windows voltou ao trabalho.");
}

#[test]
fn the_screen_gets_the_answer_as_plain_json() -> Result<(), serde_json::Error> {
    let end = DayEnd {
        mac: MacSide::Failed {
            why: "o Mac não responde".to_owned(),
        },
        windows: None,
        message: "O Mac não desligou.".to_owned(),
        asks: None,
    };
    assert_eq!(
        serde_json::to_string(&end)?,
        r#"{"mac":{"is":"failed","why":"o Mac não responde"},"windows":null,"message":"O Mac não desligou."}"#
    );
    let ask: DayEndAsk = serde_json::from_str(r#""parkNow""#)?;
    assert_eq!(ask, DayEndAsk::ParkNow);
    Ok(())
}

const MAC_ASKS: &str = "O Mac ainda não desligou: b1 continua trabalhando depois de 3 min. Nenhum agente do Mac foi parado.";

fn mac_that_asks() -> FakeMac {
    let answer =
        serde_json::json!({ "done": [], "problems": [MAC_ASKS], "stillWorking": MAC_ASKS });
    FakeMac::answering(Ok(&answer.to_string()))
}

#[tokio::test]
async fn the_mac_still_working_asks_and_the_windows_goes_free() {
    let setup = build(two_sessions(), true);
    let mac = mac_that_asks();
    let end = day_end(&setup, Some((&mac, &yes())), DayEndAsk::Park).await;
    assert_eq!(end.windows, Some(true));
    assert!(
        end.message
            .starts_with(&format!("{MAC_ASKS} O Windows está livre")),
        "{}",
        end.message
    );
    let asks = Asks {
        mac: true,
        windows: None,
    };
    assert_eq!(end.asks, Some(asks));

    let calls = setup.runner.calls().len();
    let mac = FakeMac::answering(Ok(r#"{"done":["b1"],"problems":[]}"#));
    let hello = yes();
    let again = DayEndAsk::StopAnyway {
        knowing: Vec::new(),
    };
    let end = on_both(MacPart::Asked(&mac, &hello), None, again).await;
    assert_eq!(mac.sent(), ["mac.park"]);
    assert_eq!(
        (end.message.as_str(), end.asks),
        ("O Mac desligou.", None),
        "the answer is only about the Mac"
    );
    assert_eq!(setup.runner.calls().len(), calls);
}

#[tokio::test]
async fn the_windows_still_working_asks_and_answering_leaves_the_mac_alone() {
    let mut world = two_sessions();
    world.sessions[0].busy_lists = 1000;
    let setup = build(world, true);
    let mac = FakeMac::answering(Ok(r#"{"done":["b1"],"problems":[]}"#));
    let end = day_end(&setup, Some((&mac, &yes())), DayEndAsk::Park).await;
    assert!(
        end.message
            .starts_with("O Mac desligou. O Windows ainda não está livre: side-project-b1"),
        "{}",
        end.message
    );
    assert!(stopped_on_windows(&setup).is_empty());
    assert!(!setup.store.exists());
    let Some(Asks {
        mac: false,
        windows: Some(knowing),
    }) = end.asks
    else {
        panic!("only the Windows asks: {:?}", end.asks);
    };
    assert_eq!(knowing.len(), 1);

    let again = DayEndAsk::StopAnyway { knowing };
    let end = on_both(MacPart::Settled, Some(&setup.mode), again).await;
    assert_eq!(end.asks, None);
    assert!(
        end.message.starts_with("O Windows está livre"),
        "{}",
        end.message
    );
    assert!(!end.message.contains("Mac"), "{}", end.message);
    assert_eq!(stopped_on_windows(&setup).len(), 1);
}

#[test]
fn the_answer_to_the_question_reads_as_plain_json() -> Result<(), serde_json::Error> {
    let ask: DayEndAsk = serde_json::from_str(r#"{"stopAnyway":{"knowing":["a"]}}"#)?;
    let knowing = vec!["a".to_owned()];
    assert_eq!(ask, DayEndAsk::StopAnyway { knowing });
    Ok(())
}

#[test]
fn the_sides_asked_read_as_plain_json() -> Result<(), serde_json::Error> {
    let first: DayEndReach = serde_json::from_str(r#"{"withMac":true,"again":null}"#)?;
    assert!(first.with_mac && first.again.is_none());
    let again: DayEndReach =
        serde_json::from_str(r#"{"withMac":false,"again":{"withWindows":true}}"#)?;
    assert!(!again.with_mac);
    assert_eq!(again.again, Some(DayEndAgain { with_windows: true }));
    Ok(())
}
