use std::sync::atomic::{AtomicBool, Ordering};

use serde::Deserialize;

use super::{
    BUILDER, CLAUDE, GAME, REVIEWER, Setup, World, build, finished, run, two_sessions, words,
};
use crate::Computer;
use crate::game_mode::{ModeEvent, ModeStep, ModeTarget, StepState, StillWorking, TurnsRule, Why};

#[derive(Deserialize)]
struct Case {
    on: String,
    why: String,
    names: Vec<String>,
    waited: String,
    text: String,
}

#[derive(Deserialize)]
struct Shared {
    cases: Vec<Case>,
}

#[test]
fn both_apps_ask_with_the_same_words() -> Result<(), serde_json::Error> {
    let shared = include_str!("../../../../../Tests/shared/still-working.json");
    let shared: Shared = serde_json::from_str(shared)?;
    assert_eq!(shared.cases.len(), 7);
    for case in shared.cases {
        let who = StillWorking {
            why: match case.why.as_str() {
                "slow" => Why::Slow,
                "unread" => Why::Unread,
                "changed" => Why::Changed,
                other => panic!("unknown reason: {other}"),
            },
            names: case.names,
            session_ids: Vec::new(),
            waited: case.waited,
        };
        let on = if case.on == "mac" {
            Computer::Mac
        } else {
            Computer::Windows
        };
        assert_eq!(who.words(on), case.text);
    }
    Ok(())
}

fn world(busy_lists: usize) -> World {
    let mut world = two_sessions();
    world.sessions[0].busy_lists = busy_lists;
    world
}

fn question(events: &[ModeEvent]) -> Option<(String, Vec<String>)> {
    events.iter().find_map(|event| match event {
        ModeEvent::StillWorking { text, session_ids } => Some((text.clone(), session_ids.clone())),
        _ => None,
    })
}

fn nobody_was_touched(setup: &Setup) -> bool {
    let calls = words(&setup.runner.calls(), CLAUDE);
    calls.iter().all(|call| call.starts_with("agents")) && !setup.store.exists()
}

fn anyway(knowing: &[&str]) -> ModeTarget {
    let knowing = knowing.iter().map(|&id| id.to_owned()).collect();
    ModeTarget::Game(TurnsRule::StopAnyway { knowing })
}

#[tokio::test]
async fn nobody_is_stopped_while_someone_works() {
    let setup = build(world(1000), true);
    let (ok, events) = run(&setup, GAME).await;
    assert!(!ok);
    let (text, ids) = question(&events).unwrap();
    assert!(
        text.starts_with(
            "O Windows ainda não está livre: side-project-b1 continua trabalhando depois de "
        ),
        "{text}"
    );
    assert_eq!(ids, [BUILDER]);
    assert_eq!(finished(&events), text);
    assert!(nobody_was_touched(&setup));
    assert!(!setup.mode.mode().free);
}

#[tokio::test]
async fn closing_the_bridge_during_the_wait_leaves_no_journal() {
    let setup = build(world(1000), true);
    let cancel = AtomicBool::new(false);
    let seen = AtomicBool::new(false);
    let store = setup.store.clone();
    let ok = setup
        .mode
        .switch(GAME, &cancel, &|event| {
            if matches!(event, ModeEvent::Waiting { .. }) {
                assert!(!store.exists(), "the Windows would be taken for free");
                seen.store(true, Ordering::SeqCst);
                cancel.store(true, Ordering::SeqCst);
            }
        })
        .await;
    assert!(!ok && seen.load(Ordering::SeqCst));
    assert!(nobody_was_touched(&setup));
}

#[tokio::test]
async fn a_list_that_fails_once_is_not_everyone_done() {
    let mut world = world(1000);
    world.lists_that_fail = 2..4;
    let setup = build(world, true);
    let (ok, events) = run(&setup, GAME).await;
    assert!(!ok);
    assert!(
        question(&events)
            .unwrap()
            .0
            .contains("continua trabalhando")
    );
    assert!(nobody_was_touched(&setup));
}

#[tokio::test]
async fn a_list_that_never_comes_back_asks_and_says_so() {
    let mut world = world(1000);
    world.lists_that_fail = 2..100_000;
    let setup = build(world, true);
    let (ok, events) = run(&setup, GAME).await;
    assert!(!ok);
    let (text, _) = question(&events).unwrap();
    assert!(
        text.contains("não consegui ver se os agentes terminaram"),
        "{text}"
    );
    assert!(nobody_was_touched(&setup));
}

#[tokio::test]
async fn stopping_anyway_stops_who_was_in_the_question_and_asks_again_about_someone_new() {
    let setup = build(world(1000), true);
    let (ok, events) = run(&setup, anyway(&[BUILDER])).await;
    assert!(ok, "{events:?}");
    assert_eq!(question(&events), None);
    assert!(setup.store.exists());

    let mut both = world(1000);
    both.sessions[1].alive = true;
    both.sessions[1].busy_lists = 1000;
    let setup = build(both, true);
    let (ok, events) = run(&setup, anyway(&[BUILDER])).await;
    assert!(!ok);
    let (text, ids) = question(&events).unwrap();
    assert!(
        text.contains("começou a trabalhar depois da pergunta"),
        "{text}"
    );
    assert!(!text.contains("side-project-b1"), "{text}");
    assert_eq!(ids, [BUILDER, REVIEWER]);
    assert!(nobody_was_touched(&setup));
}

#[tokio::test]
async fn whoever_opens_during_the_wait_is_waited_for_and_written_down() {
    let mut world = world(3);
    let mut late = world.sessions.remove(1);
    late.alive = true;
    late.busy_lists = 3;
    world.joins_at = Some((2, late));
    let setup = build(world, true);
    let (ok, events) = run(&setup, GAME).await;
    assert!(ok, "{events:?}");
    let parked = setup.store.load().unwrap().unwrap();
    let ids: Vec<&str> = parked
        .sessions
        .iter()
        .map(|one| one.session_id.as_str())
        .collect();
    assert_eq!(ids, [BUILDER, REVIEWER]);
}

#[test]
fn the_question_reaches_the_screen_as_plain_json() -> Result<(), serde_json::Error> {
    let event = ModeEvent::StillWorking {
        text: "b1".to_owned(),
        session_ids: vec!["a".to_owned()],
    };
    assert_eq!(
        serde_json::to_string(&event)?,
        r#"{"kind":"stillWorking","text":"b1","sessionIds":["a"]}"#
    );
    Ok(())
}

#[tokio::test]
async fn cancelling_when_the_wait_has_just_ended_stops_nobody() {
    let setup = build(world(2), true);
    let cancel = AtomicBool::new(false);
    let events = std::sync::Mutex::new(Vec::new());
    let ok = setup
        .mode
        .switch(GAME, &cancel, &|event| {
            if matches!(
                event,
                ModeEvent::Step {
                    step: ModeStep::WaitTurns,
                    state: StepState::Done(None)
                }
            ) {
                cancel.store(true, Ordering::SeqCst);
            }
            events.lock().unwrap().push(event);
        })
        .await;
    assert!(cancel.load(Ordering::SeqCst), "the wait ended");
    assert!(!ok, "cancelled, and yet the Windows was freed");
    assert!(finished(&events.into_inner().unwrap()).starts_with("Cancelado"));
    assert!(nobody_was_touched(&setup));
    assert!(!setup.mode.mode().free);
}
