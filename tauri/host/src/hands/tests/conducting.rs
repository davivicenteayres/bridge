use super::moving::{AGENT, There, talk_of};
use super::receiving::{landing, receiver};
use std::collections::BTreeSet;
use std::time::Duration;

use super::*;
use crate::code::guarded::Guarded;
use crate::code::repo::Sha;
use crate::crossing::ledger::Landing;
use crate::crossing::ledger::{LeftOut, Phase, Proof, WhyLeftOut};
use crate::hands::moving::now;
use crate::hands::stuck::MAY_STILL_GO;
use crate::hands::{Answers, Looking, May, WithCode};

pub(super) const THERE: MachineId = OTHER;
const BIG: u64 = 1000;
const PATIENCE: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fault {
    Request,
    Answer,
    AnswerAndAllAfter,
    AllFrom,
    ForgottenFrom,
}

pub(super) struct Wire<'a> {
    there: &'a There,
    ids: [MachineId; 2],
    fault: Option<(usize, Fault)>,
    refuses_the_box: Option<Lost>,
    is_off_for_orders: bool,
    cancels_at: Option<usize>,
    is_direct: Result<bool, Lost>,
    says: Result<(), Because>,
    asked_big: StdMutex<Vec<u64>>,
    presses_on: Option<&'a There>,
    pressed: StdMutex<Vec<Result<Followed, Why>>>,
    left_out: StdMutex<Vec<LeftOut>>,
    pub(super) asked_code: StdMutex<Vec<Guarded>>,
    step: AtomicU64,
}

impl<'a> Wire<'a> {
    pub(super) fn new(there: &'a There, fault: Option<(usize, Fault)>) -> Self {
        Self {
            there,
            ids: [MAC, THERE],
            fault,
            refuses_the_box: None,
            is_off_for_orders: false,
            cancels_at: None,
            is_direct: Ok(true),
            says: Ok(()),
            asked_big: StdMutex::default(),
            presses_on: None,
            pressed: StdMutex::default(),
            left_out: StdMutex::default(),
            asked_code: StdMutex::default(),
            step: AtomicU64::new(0),
        }
    }

    async fn carry<T>(&self, work: impl Future<Output = T>) -> Result<T, Lost> {
        let step = usize::try_from(self.step.fetch_add(1, Ordering::Relaxed)).unwrap();
        match self.fault {
            Some((at, Fault::Request)) if at == step => Err(Lost::Line),
            Some((at, Fault::AllFrom)) if at <= step => Err(Lost::Line),
            Some((at, Fault::ForgottenFrom)) if at <= step => Err(Lost::Forgotten),
            Some((at, Fault::AnswerAndAllAfter)) if at < step => Err(Lost::Line),
            Some((at, Fault::Answer | Fault::AnswerAndAllAfter)) if at == step => {
                work.await;
                Err(Lost::Line)
            }
            _ => Ok(work.await),
        }
    }

    fn is_cancelled(&self) -> bool {
        self.cancels_at.is_some_and(|at| self.steps() >= at)
    }

    pub(super) fn steps(&self) -> usize {
        usize::try_from(self.step.load(Ordering::Relaxed)).unwrap()
    }
}

impl Far for Wire<'_> {
    fn machine(&self) -> MachineId {
        self.ids[1]
    }

    async fn begin(&self, moving: &Moving, _is_cancelled: Cancelled<'_>) -> Result<Outcome, Lost> {
        if let Some(why) = self.refuses_the_box {
            return Err(why);
        }
        if self.is_off_for_orders {
            return Err(Lost::NeverSent);
        }
        let data = serde_json::to_string(moving).unwrap();
        let hands = &self.there.hands;
        self.carry(hands.act(self.ids[0], Action::Move, &data, &|| true))
            .await
    }

    async fn follow(&self, following: &Following) -> Result<Outcome, Lost> {
        if let (Some(here), Following::Land { .. }) = (self.presses_on, following) {
            let pressed = here.hands.turn_on_here_anyway(AGENT).await;
            self.pressed.lock().unwrap().push(pressed);
        }
        self.carry(self.there.follow(self.ids[0], following)).await
    }

    async fn look(&self, looking: &Looking, _is_cancelled: Cancelled<'_>) -> Result<Outcome, Lost> {
        let data = serde_json::to_string(looking).unwrap();
        let hands = &self.there.hands;
        self.carry(hands.act(self.ids[0], Action::Code, &data, &|| true))
            .await
    }

    async fn piece(&self, crossing: &CrossingId, at: u64) -> Result<Result<Vec<u8>, Why>, Lost> {
        self.carry(self.there.hands.piece(self.ids[0], crossing, at))
            .await
    }

    async fn give_piece(
        &self,
        crossing: &CrossingId,
        at: u64,
        piece: &[u8],
    ) -> Result<Result<u64, Why>, Lost> {
        let kept = self
            .there
            .hands
            .keep(self.ids[0], crossing, at, piece.to_vec());
        self.carry(kept).await
    }

    async fn is_direct(&self) -> Result<bool, Lost> {
        self.is_direct
    }
}

async fn go(here: &There, wire: &Wire<'_>, brings: bool) -> Moved {
    go_with(here, wire, brings, None).await
}

pub(super) async fn go_with(
    here: &There,
    wire: &Wire<'_>,
    brings: bool,
    code: Option<(&Sha, bool)>,
) -> Moved {
    lands_with(here, wire, brings, landing(), code).await
}

pub(super) async fn lands_with(
    here: &There,
    wire: &Wire<'_>,
    brings: bool,
    landing: Landing,
    code: Option<(&Sha, bool)>,
) -> Moved {
    let accepts = |shown: Guarded| -> Answers<'_> {
        wire.asked_code.lock().unwrap().push(shown);
        Box::pin(std::future::ready(code.is_some_and(|(_, says)| says)))
    };
    let errand = Errand {
        told: &|_, _| {},
        is_cancelled: &|| wire.is_cancelled(),
        opens_without: &|left_out| wire.left_out.lock().unwrap().push(left_out),
        big: BIG,
        goes_big: &|bytes| {
            wire.asked_big.lock().unwrap().push(bytes);
            Box::pin(std::future::ready(wire.says))
        },
        code: code.map(|(seen, _)| WithCode {
            seen,
            accepts: &accepts,
        }),
    };
    if brings {
        let hands = &here.hands;
        hands.bring_here(wire, AGENT, landing, errand).await
    } else {
        let hands = &here.hands;
        hands.send_away(wire, AGENT, landing, errand).await
    }
}

pub(crate) fn pair(brings: bool) -> (There, There) {
    if brings {
        (receiver(), There::new())
    } else {
        (There::new(), receiver())
    }
}

fn awake(there: &There) -> bool {
    there.agent().status.is_some()
}

pub(super) fn check(here: &There, there: &There, moved: Moved, brings: bool, case: &str) {
    let (from, to) = if brings { (there, here) } else { (here, there) };
    let awake = (awake(from), awake(to));
    match moved {
        Moved::Arrived(Arrival::Awake) => assert_eq!(awake, (false, true), "{case}"),
        Moved::Stayed(_) => assert_eq!(awake, (true, false), "{case}"),
        Moved::Unsettled(_) => assert_ne!(awake, (true, true), "{case}"),
        Moved::Arrived(_) | Moved::ArrivedStillListed(_) => panic!("{case}: {moved:?}"),
    }
    let holder = if awake.1 { to } else { from };
    let talk = fs::read_to_string(talk_of(&holder.place));
    assert_eq!(talk.unwrap(), "a\n", "{case}");
}

#[tokio::test(start_paused = true)]
async fn one_that_stays_on_the_list_where_it_left_is_told_on_arrival() {
    for brings in [false, true] {
        let (here, there) = pair(brings);
        let from = if brings { &there } else { &here };
        from.saves(Some(&["--model", "haiku"]), Some("/work/docs-b1"));
        let moved = go(&here, &Wire::new(&there, None), brings).await;
        assert_eq!(moved, Moved::ArrivedStillListed(Arrival::Awake));
        assert_eq!((from.did("stop"), from.did("rm")), (1, 0));
        assert!(from.agent().is_listed && from.agent().status.is_none());
    }
}

#[tokio::test(start_paused = true)]
async fn an_agent_is_sent_and_brought_and_told_how_much_went() {
    for brings in [false, true] {
        let (here, there) = pair(brings);
        let wire = Wire::new(&there, None);
        let moved = go(&here, &wire, brings).await;
        assert_eq!(moved, Moved::Arrived(Arrival::Awake));
        check(&here, &there, moved, brings, "clean");
        assert!(here.hands.settle(&wire).await.is_empty());
    }
}

#[tokio::test(start_paused = true)]
async fn whatever_is_lost_and_whoever_closes_there_are_never_two_awake() {
    for brings in [false, true] {
        let (here, there) = pair(brings);
        let wire = Wire::new(&there, None);
        go(&here, &wire, brings).await;
        let steps = wire.steps();
        assert!(steps >= 3, "{steps}");
        for step in 0..steps {
            for fault in [Fault::Request, Fault::Answer, Fault::AnswerAndAllAfter] {
                for closes in [None, Some(true), Some(false)] {
                    let case = format!("{brings} {step} {fault:?} {closes:?}");
                    let (mut here, mut there) = pair(brings);
                    let wire = Wire::new(&there, Some((step, fault)));
                    let mut moved = go(&here, &wire, brings).await;
                    check(&here, &there, moved, brings, &case);
                    if closes == Some(true) {
                        here = here.reopen();
                        here.hands.turn_on_what_never_left().await;
                    } else if closes == Some(false) {
                        there = there.reopen();
                        there.hands.turn_on_what_never_left().await;
                    }
                    let whole = Wire::new(&there, None);
                    let ends = here.hands.settle(&whole).await;
                    if let Some((_, end)) = ends.first() {
                        moved = *end;
                    }
                    assert!(!matches!(moved, Moved::Unsettled(_)), "{case}: {moved:?}");
                    check(&here, &there, moved, brings, &case);
                    assert!(here.hands.settle(&whole).await.is_empty(), "{case}");
                }
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_kind_the_other_does_not_know_is_refused_before_the_agent_stops() {
    let newer = Landing {
        kind: AgentKind::Unknown,
        ..landing()
    };
    for brings in [false, true] {
        let (here, there) = pair(brings);
        let wire = Wire::new(&there, None);
        let moved = lands_with(&here, &wire, brings, newer.clone(), None).await;
        let refused = Moved::Stayed(Because::Refused(Why::KindUnknown));
        assert_eq!(moved, refused, "{brings}");
        check(&here, &there, moved, brings, "kind");
        let from = if brings { &there } else { &here };
        assert_eq!((from.did("stop"), from.did("--resume")), (0, 0), "{brings}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_newer_move_asks_for_an_update_and_one_with_no_kind_is_not_understood() {
    let there = There::new();
    let crossing = "a".repeat(32);
    let lands = |kind: &str| format!(r#"{{{kind}"name":"docs-1","preset":"docs","model":"x"}}"#);
    let fits = |kind| {
        format!(
            r#"{{"fits":{{"agent":"{AGENT}","landing":{}}}}}"#,
            lands(kind)
        )
    };
    let give = |kind| format!(r#"{{"give":{{{kind}"crossing":"{crossing}","agent":"{AGENT}"}}}}"#);
    let take = |kind| {
        let landing = lands(kind);
        format!(r#"{{"take":{{"crossing":"{crossing}","agent":"{AGENT}","landing":{landing}}}}}"#)
    };
    for (kind, why) in [
        (r#""kind":"codex","#, Why::KindUnknown),
        ("", Why::NotUnderstood),
    ] {
        for (action, data) in [
            (Action::Follow, fits(kind)),
            (Action::Move, give(kind)),
            (Action::Move, take(kind)),
        ] {
            let told = there.hands.act(MAC, action, &data, &|| true).await;
            assert_eq!(told, Outcome::NotDone(why), "{data}");
        }
    }
    assert_eq!((there.did("stop"), there.phase('a')), (0, None));
}

#[tokio::test(start_paused = true)]
async fn a_move_says_which_of_the_two_has_no_claude() {
    for (brings, lacks_here, why) in [
        (false, false, Why::NoClaude),
        (true, false, Why::NoClaude),
        (false, true, Why::NoClaudeHere),
        (true, true, Why::NoClaudeHere),
    ] {
        let (here, there) = pair(brings);
        let lacks = if lacks_here { &here } else { &there };
        lacks.agent().has_claude = false;
        let moved = go(&here, &Wire::new(&there, None), brings).await;
        let case = format!("{brings} {lacks_here}");
        assert_eq!(moved, Moved::Stayed(Because::Refused(why)), "{case}");
        check(&here, &there, moved, brings, &case);
    }
}

#[tokio::test(start_paused = true)]
async fn a_box_that_is_cancelled_or_fails_leaves_the_agent_where_it_was() {
    for brings in [false, true] {
        for (lost, because) in [
            (Lost::NotConfirmed, Because::NotConfirmed),
            (Lost::BoxFailed, Because::BoxFailed),
        ] {
            let (here, there) = pair(brings);
            let mut wire = Wire::new(&there, None);
            wire.refuses_the_box = Some(lost);
            let moved = go(&here, &wire, brings).await;
            assert_eq!(moved, Moved::Stayed(because));
            check(&here, &there, moved, brings, "no box");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn whoever_moves_opens_without_power_or_reading_outside_and_that_is_told_first() {
    for brings in [false, true] {
        for (skips_permissions, reads_outside) in [(false, false), (true, false), (false, true)] {
            let (here, there) = pair(brings);
            let to = if brings { &here } else { &there };
            powers(to, skips_permissions, reads_outside, !brings);
            let left_out = LeftOut {
                why: (skips_permissions || reads_outside)
                    .then_some(WhyLeftOut::Through(if brings { THERE } else { MAC })),
                skips_permissions,
                reads_outside,
            };
            let wire = Wire::new(&there, None);
            let moved = go(&here, &wire, brings).await;
            assert_eq!(moved, Moved::Arrived(Arrival::Awake));
            assert_eq!(*wire.left_out.lock().unwrap(), [left_out]);
            let known = to.arrivals.ledger().all().unwrap().remove(0);
            assert_eq!(known.left_out, left_out);
            assert_eq!(opened_with(to), (false, false));
        }
    }
}

#[tokio::test(start_paused = true)]
async fn an_order_that_comes_late_finds_its_crossing_dead() {
    let there = There::new();
    let crossing = super::moving::id('a');
    let back = Following::Back {
        crossing: crossing.clone(),
    };
    let closed = Outcome::NotDone(Why::CrossingClosed);
    assert_eq!(there.follow(MAC, &back).await, closed);
    assert_eq!(there.give(MAC, crossing).await, closed);
    assert_eq!(
        (there.did("stop"), there.phase('a')),
        (0, Some(Phase::Dead))
    );
}

#[tokio::test(start_paused = true)]
async fn an_unreadable_crossing_does_not_hold_back_another() {
    let there = There::new();
    there.left('a').await;
    let broken = there.arrivals.ledger().folder_of(&super::moving::id('b'));
    fs::create_dir(&broken).unwrap();
    fs::write(broken.join("state.json"), "{").unwrap();
    let back = Following::Back {
        crossing: super::moving::id('a'),
    };
    let done = Outcome::Followed(Followed::Back);
    assert_eq!(there.follow(MAC, &back).await, done);
}

#[tokio::test(start_paused = true)]
async fn an_agent_that_lives_there_never_wakes_here_when_bringing_it_fails() {
    let (here, there) = pair(false);
    here.place.with_choices();
    let moved = go(&here, &Wire::new(&there, None), false).await;
    assert_eq!(moved, Moved::Arrived(Arrival::Awake));
    here.agent().is_listed = true;
    for step in 0..2 {
        let wire = Wire::new(&there, Some((step, Fault::AnswerAndAllAfter)));
        go(&here, &wire, true).await;
        assert_eq!(here.say().await, Outcome::NotDone(Why::Moving), "{step}");
        assert!(!awake(&here), "{step}");
        here.hands.settle(&Wire::new(&there, None)).await;
        assert_eq!(here.say().await, Outcome::NotDone(Why::Moving), "{step}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_computer_that_is_off_never_stops_the_agent_here() {
    let (here, there) = pair(false);
    let wire = Wire::new(&there, Some((0, Fault::AnswerAndAllAfter)));
    let moved = go(&here, &wire, false).await;
    assert_eq!(moved, Moved::Stayed(Because::LineLost));
    assert_eq!(here.did("stop"), 0);
}

#[tokio::test(start_paused = true)]
async fn an_order_that_never_left_turns_the_agent_on_with_nobody_to_ask() {
    for brings in [false, true] {
        for is_cancelled in [false, true] {
            let (here, there) = pair(brings);
            let mut wire = Wire::new(&there, None);
            wire.refuses_the_box = is_cancelled.then_some(Lost::NotConfirmed);
            wire.is_off_for_orders = true;
            let moved = go(&here, &wire, brings).await;
            check(&here, &there, moved, brings, "never sent");
            assert!(matches!(moved, Moved::Stayed(_)), "{moved:?}");
            assert!(wire.steps() <= 1);
            assert!(here.hands.settle(&wire).await.is_empty());
        }
    }
}

#[tokio::test(start_paused = true)]
async fn cancelling_at_any_piece_leaves_the_agent_where_it_was() {
    for brings in [false, true] {
        for at in 1..=3 {
            let (here, there) = pair(brings);
            let mut wire = Wire::new(&there, None);
            wire.cancels_at = Some(at);
            let moved = go(&here, &wire, brings).await;
            check(&here, &there, moved, brings, "cancelled");
            if at < 3 {
                assert_eq!(moved, Moved::Stayed(Because::Cancelled));
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn the_person_turns_it_on_here_and_is_told_if_there_are_two() {
    for step in [1, 3] {
        let (here, there) = pair(false);
        let wire = Wire::new(&there, Some((step, Fault::AnswerAndAllAfter)));
        let moved = go(&here, &wire, false).await;
        assert!(matches!(moved, Moved::Unsettled(_)), "{moved:?}");
        let on = here.hands.turn_on_here_anyway(AGENT).await;
        assert_eq!(on, Ok(Followed::Back));
        assert!(awake(&here));
        let ends = here.hands.settle(&Wire::new(&there, None)).await;
        let is_there = awake(&there);
        assert_eq!(is_there, step == 3);
        assert_eq!(ends[0].1 == Moved::Unsettled(Because::TwoAwake), is_there);
    }
}

#[tokio::test(start_paused = true)]
async fn a_computer_that_opens_again_alone_frees_what_it_was_bringing() {
    let (here, there) = pair(true);
    let wire = Wire::new(&there, None);
    let crossing = super::moving::id('a');
    let ledger = here.arrivals.ledger();
    ledger
        .asking(&crossing, THERE, AGENT, landing(), 100)
        .unwrap();
    let here = here.reopen();
    here.hands.turn_on_what_never_left().await;
    assert_eq!(here.phase('a'), Some(Phase::Dead));
    let moved = go(&here, &wire, true).await;
    assert_eq!(moved, Moved::Arrived(Arrival::Awake));
}

async fn may(there: &There, now: u64) -> Vec<May> {
    let stuck = there.hands.stuck_at(now).await.unwrap();
    stuck.into_iter().map(|one| one.may).collect()
}

#[tokio::test(start_paused = true)]
async fn an_agent_that_went_and_was_never_heard_of_may_be_turned_on_here() {
    let here = There::new();
    let later = now() + MAY_STILL_GO;
    here.left('a').await;
    assert_eq!(may(&here, now()).await, []);
    assert_eq!(may(&here, later + 5).await, [May::TurnOnAnyway]);
    let begun = now() - 2 * MAY_STILL_GO;
    here.started('a', begun);
    assert_eq!(may(&here, now()).await, [May::TurnOnAnyway]);
    assert!(here.hands.closes_to_moves(Duration::ZERO));
    let piece = here.hands.piece(MAC, &super::moving::id('a'), 0).await;
    assert!(piece.is_ok());
    assert_eq!(may(&here, now()).await, []);
    assert!(!here.hands.closes_to_moves(Duration::from_secs(60)));
    let on = here.hands.turn_on_here_anyway(AGENT).await;
    assert_eq!(on, Ok(Followed::Back));
    assert_eq!(may(&here, later + 5).await, []);
    here.agent().status = None;
    assert_eq!(may(&here, now()).await, []);
}

#[tokio::test(start_paused = true)]
async fn one_that_came_back_without_waking_has_a_button_until_it_wakes() {
    for by_the_terminal in [false, true] {
        let here = There::new();
        here.left('a').await;
        here.agent().comes_back = false;
        let ledger = here.arrivals.ledger();
        let id = super::moving::id('a');
        let proof = Some(Proof::NeverArrives);
        ledger.back(&id, MAC, proof, now()).unwrap();
        assert_eq!(may(&here, now()).await, [May::TurnOn]);
        if by_the_terminal {
            here.agent().wakes();
        } else {
            here.agent().comes_back = true;
            let on = here.hands.turn_on_here_anyway(AGENT).await;
            assert_eq!(on, Ok(Followed::Back));
        }
        assert_eq!(may(&here, now()).await, []);
        here.agent().status = None;
        assert_eq!(may(&here, now()).await, [], "{by_the_terminal}");
    }
}

#[tokio::test(start_paused = true)]
async fn one_that_arrived_asleep_may_be_turned_on_until_it_is_awake() {
    let (here, there) = pair(true);
    here.agent().comes_back = false;
    let moved = go(&here, &Wire::new(&there, None), true).await;
    assert_eq!(moved, Moved::Arrived(Arrival::Asleep));
    let stuck = here.hands.stuck_at(now()).await.unwrap();
    assert_eq!((stuck.len(), stuck[0].may), (1, May::TurnOn));
    assert_eq!(stuck[0].name.as_deref(), Some(landing().name.as_str()));
    here.agent().comes_back = true;
    here.hands.turn_on_here_anyway(AGENT).await.unwrap();
    assert_eq!(may(&here, now()).await, []);
}

#[tokio::test(start_paused = true)]
async fn whoever_receives_can_cancel_what_stopped_halfway() {
    let (from, to) = (There::new(), receiver());
    let total = from.left('a').await;
    let taking = |digit| Taking {
        crossing: super::moving::id(digit),
        agent: AGENT.to_owned(),
        total,
        landing: landing(),
    };
    let take = |digit| serde_json::to_string(&Moving::Take(taking(digit))).unwrap();
    let hands = &to.hands;
    hands.act(MAC, Action::Move, &take('a'), &|| true).await;
    let busy = hands.act(OTHER, Action::Move, &take('b'), &|| true).await;
    assert_eq!(busy, Outcome::NotDone(Why::OneAtATime));
    let later = now() + MAY_STILL_GO + 5;
    assert_eq!(may(&to, now()).await, []);
    assert_eq!(may(&to, later).await, [May::Cancel]);
    let cancelled = hands.cancel_coming(&super::moving::id('a')).await;
    assert_eq!(may(&to, later).await, []);
    assert_eq!(cancelled, Ok(Followed::NeverArrives));
    let free = hands.act(OTHER, Action::Move, &take('b'), &|| true).await;
    assert_eq!(free, Outcome::Followed(Followed::Have(0)));
}

#[cfg(unix)]
pub(crate) async fn cut_short(here: &There, there: &There, ids: [MachineId; 2]) {
    let mut wire = Wire::new(there, Some((1, Fault::AnswerAndAllAfter)));
    wire.ids = ids;
    let moved = go(here, &wire, false).await;
    assert!(matches!(moved, Moved::Unsettled(_)), "{moved:?}");
    assert!(here.hands.is_open_with(ids[1]));
}

pub(crate) async fn left_unsure(here: &There, there: &There, step: usize) {
    let wire = Wire::new(there, Some((step, Fault::AnswerAndAllAfter)));
    let moved = go(here, &wire, false).await;
    assert!(matches!(moved, Moved::Unsettled(_)), "{moved:?}");
}

pub(crate) async fn two_awake(brings: bool) -> (There, There) {
    let (here, there) = pair(brings);
    here.place.with_choices();
    there.place.with_choices();
    let last = if brings { 2 } else { 3 };
    let fault = if brings {
        Fault::AllFrom
    } else {
        Fault::AnswerAndAllAfter
    };
    let wire = Wire::new(&there, Some((last, fault)));
    let moved = go(&here, &wire, brings).await;
    assert!(matches!(moved, Moved::Unsettled(_)), "{moved:?}");
    let from = if brings { &there } else { &here };
    let on = from.hands.turn_on_here_anyway(AGENT).await;
    assert_eq!(on, Ok(Followed::Back));
    assert!(awake(&here) && awake(&there));
    (here, there)
}

#[tokio::test(start_paused = true)]
async fn two_awake_are_told_until_one_stops_and_that_one_stays_locked() {
    let two = Moved::Unsettled(Because::TwoAwake);
    for brings in [false, true] {
        for stops_here in [false, true] {
            for lost in [None, Some(0), Some(1), Some(2)] {
                let case = format!("{brings} {stops_here} {lost:?}");
                let (here, there) = two_awake(brings).await;
                let whole = Wire::new(&there, None);
                for _ in 0..2 {
                    let ends = here.hands.settle(&whole).await;
                    assert_eq!((ends.len(), ends[0].1), (1, two), "{case}");
                }
                let (stopped, alive) = if stops_here {
                    (&here, &there)
                } else {
                    (&there, &here)
                };
                stopped.agent().status = None;
                if let Some(step) = lost {
                    let wire = Wire::new(&there, Some((step, Fault::AnswerAndAllAfter)));
                    here.hands.settle(&wire).await;
                }
                for (_, end) in here.hands.settle(&whole).await {
                    assert!(!matches!(end, Moved::Unsettled(_)), "{case}: {end:?}");
                }
                assert!(here.hands.settle(&whole).await.is_empty(), "{case}");
                alive.agent().status = None;
                assert_eq!(stopped.say().await, Outcome::NotDone(Why::Moving), "{case}");
                assert!(!awake(stopped), "{case}");
                assert_ne!(alive.say().await, Outcome::NotDone(Why::Moving), "{case}");
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn turning_it_on_here_is_refused_while_the_crossing_is_under_way() {
    let (here, there) = pair(false);
    let mut wire = Wire::new(&there, None);
    wire.presses_on = Some(&here);
    let moved = go(&here, &wire, false).await;
    assert_eq!(moved, Moved::Arrived(Arrival::Awake));
    let pressed = wire.pressed.lock().unwrap().clone();
    assert!(!pressed.is_empty());
    assert!(pressed.iter().all(|one| *one == Err(Why::OneAtATime)));
    check(&here, &there, moved, false, "pressed");
}

#[tokio::test(start_paused = true)]
async fn an_agent_locked_on_both_sides_is_turned_on_by_the_person_on_either() {
    for brings in [false, true] {
        for wants_here in [false, true] {
            let case = format!("{brings} {wants_here}");
            let (here, there) = two_awake(brings).await;
            let (from, to) = if brings {
                (&there, &here)
            } else {
                (&here, &there)
            };
            let known = from.arrivals.ledger().all().unwrap().remove(0);
            let (id, total) = (known.id, known.total.unwrap());
            let (from_with, to_with) = if brings { (MAC, THERE) } else { (THERE, MAC) };
            for side in [&here, &there] {
                side.agent().status = None;
            }
            let release = Following::Release {
                crossing: id.clone(),
                total,
            };
            from.follow(from_with, &release).await;
            let way = Following::GiveWay { crossing: id };
            to.follow(to_with, &way).await;
            for side in [&here, &there] {
                assert_eq!(side.say().await, Outcome::NotDone(Why::Moving), "{case}");
            }
            let (wanted, other) = if wants_here {
                (&here, &there)
            } else {
                (&there, &here)
            };
            let on = wanted.hands.turn_on_here_anyway(AGENT).await;
            assert_eq!(on, Ok(Followed::Back), "{case}");
            let again = wanted.hands.turn_on_here_anyway(AGENT).await;
            assert_eq!(again, Err(Why::CrossingClosed), "{case}");
            let whole = Wire::new(&there, None);
            for (_, end) in here.hands.settle(&whole).await {
                assert!(!matches!(end, Moved::Unsettled(_)), "{case}: {end:?}");
            }
            assert!(awake(wanted) && !awake(other), "{case}");
            assert_eq!(other.say().await, Outcome::NotDone(Why::Moving), "{case}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn turning_on_the_old_copy_is_told_while_the_other_is_awake() {
    let (here, there) = pair(false);
    let whole = Wire::new(&there, None);
    let moved = go(&here, &whole, false).await;
    assert_eq!(moved, Moved::Arrived(Arrival::Awake));
    let awake_one = there.hands.turn_on_here_anyway(AGENT).await;
    assert_eq!(awake_one, Err(Why::CrossingClosed));
    let on = here.hands.turn_on_here_anyway(AGENT).await;
    assert_eq!(on, Ok(Followed::Back));
    let calls = here.runner.calls();
    let resumed = calls
        .iter()
        .find(|call| call.arguments.iter().any(|one| one == "--resume"));
    let resumed = resumed.unwrap();
    let folder = here.place.project().to_str().unwrap().to_owned();
    assert!(resumed.folder.as_ref() == Some(&folder) || resumed.arguments.contains(&folder));
    assert!(
        resumed
            .arguments
            .windows(2)
            .any(|two| two == ["--name", "docs-1"])
    );
    let ends = here.hands.settle(&whole).await;
    assert_eq!(ends[0].1, Moved::Unsettled(Because::TwoAwake));
}

pub(super) fn powers(there: &There, skips: bool, reads: bool, is_marked: bool) {
    let file = there.place.0.join("KiwiBridge").join("presets.json");
    let mut all: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    for preset in all["presets"].as_array_mut().unwrap() {
        preset["skipPermissions"] = skips.into();
        preset["readOutside"] = reads.into();
        preset["openFromOthers"] = is_marked.into();
        preset["openFromOutside"] = true.into();
    }
    fs::write(&file, all.to_string()).unwrap();
}

pub(super) fn opened_with(there: &There) -> (bool, bool) {
    let calls = there.runner.calls();
    let mut resumed = calls.iter().rev();
    let resumed = resumed.find(|call| call.arguments.iter().any(|one| one == "--resume"));
    let arguments = &resumed.unwrap().arguments;
    let has = |word: &str| arguments.iter().any(|one| one.contains(word));
    (has("--dangerously-skip-permissions"), has("PreToolUse"))
}

pub(super) fn both_control(here: &There, there: &There) {
    here.hands.these_control(BTreeSet::from([THERE]));
    there.hands.these_control(BTreeSet::from([MAC]));
}

#[tokio::test(start_paused = true)]
async fn between_two_that_control_the_power_stays_only_with_a_marked_preset() {
    for (brings, is_marked) in [(false, true), (true, true), (true, false)] {
        for (skips, reads) in [(true, false), (false, true)] {
            let case = format!("{brings} {is_marked} {skips}");
            let (here, there) = pair(brings);
            both_control(&here, &there);
            let to = if brings { &here } else { &there };
            powers(to, skips, reads, is_marked);
            let wire = Wire::new(&there, None);
            let moved = go(&here, &wire, brings).await;
            assert_eq!(moved, Moved::Arrived(Arrival::Awake), "{case}");
            let kept = (skips && is_marked, reads && is_marked);
            assert_eq!(opened_with(to), kept, "{case}");
            let why = (!is_marked).then_some(WhyLeftOut::NotOpenFromOutside);
            let told = wire.left_out.lock().unwrap().clone();
            assert_eq!((told.len(), told[0].why), (1, why), "{case}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn the_folder_is_never_trusted_for_what_comes_from_one_that_only_receives() {
    for brings in [false, true] {
        for from_one_that_controls in [true, false] {
            let case = format!("{brings} {from_one_that_controls}");
            let (here, there) = pair(brings);
            both_control(&here, &there);
            let to = if brings { &here } else { &there };
            if !from_one_that_controls {
                to.hands.these_control(BTreeSet::new());
            }
            powers(to, false, false, true);
            let settings = to.place.0.join("KiwiBridge").join("settings.json");
            fs::write(settings, r#"{"aceitaAvisos":true}"#).unwrap();
            to.agent().is_folder_trusted = false;
            let wire = Wire::new(&there, None);
            let moved = go(&here, &wire, brings).await;
            let (arrival, asked) = if from_one_that_controls {
                (Arrival::Awake, 1)
            } else {
                (Arrival::Asleep, 0)
            };
            assert_eq!(moved, Moved::Arrived(arrival), "{case}");
            assert_eq!(to.agent().asked_to_trust, asked, "{case}");
            assert_eq!(to.agent().is_folder_trusted, asked == 1, "{case}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_talk_that_was_where_only_orders_come_in_never_gets_the_power_back() {
    let server = MachineId::new([9; 32]);
    let (here, there) = pair(false);
    both_control(&here, &there);
    here.place.with_choices();
    powers(&here, true, false, true);
    powers(&there, true, false, true);
    let mut from_server = landing();
    from_server.through = Some(server);
    let ledger = here.arrivals.ledger();
    let old = super::moving::id('b');
    ledger.asking(&old, server, AGENT, from_server, 1).unwrap();
    here.arrivals.fate(&old, server, AGENT, 2).unwrap();
    let wire = Wire::new(&there, None);
    let through = Some(WhyLeftOut::Through(server));
    assert_eq!(
        go(&here, &wire, false).await,
        Moved::Arrived(Arrival::Awake)
    );
    assert_eq!(opened_with(&there), (false, false));
    assert_eq!(wire.left_out.lock().unwrap()[0].why, through);
    let wire = Wire::new(&there, None);
    assert_eq!(go(&here, &wire, true).await, Moved::Arrived(Arrival::Awake));
    assert_eq!(opened_with(&here), (false, false));
    assert_eq!(wire.left_out.lock().unwrap()[0].why, through);
}

#[tokio::test(start_paused = true)]
async fn turning_it_on_here_can_be_tried_again_and_says_first_what_is_missing() {
    for wants_here in [true, false] {
        let (here, there) = two_awake(false).await;
        for side in [&here, &there] {
            side.agent().status = None;
        }
        let known = here.arrivals.ledger().all().unwrap().remove(0);
        let release = Following::Release {
            crossing: known.id.clone(),
            total: known.total.unwrap(),
        };
        here.follow(THERE, &release).await;
        let way = Following::GiveWay { crossing: known.id };
        there.follow(MAC, &way).await;
        let wanted = if wants_here { &here } else { &there };
        if !wants_here {
            let file = there.place.0.join("KiwiBridge").join("presets.json");
            let text = fs::read(&file).unwrap();
            fs::write(&file, r#"{"presets":[],"version":1}"#).unwrap();
            let missing = there.hands.turn_on_here_anyway(AGENT).await;
            assert_eq!(missing, Err(Why::PresetClosed));
            assert_eq!(there.say().await, Outcome::NotDone(Why::Moving));
            fs::write(&file, text).unwrap();
        }
        wanted.agent().is_listed = false;
        wanted.agent().comes_back = false;
        let first = wanted.hands.turn_on_here_anyway(AGENT).await;
        assert_eq!(first, Ok(Followed::BackAsleep), "{wants_here}");
        wanted.agent().comes_back = true;
        let second = wanted.hands.turn_on_here_anyway(AGENT).await;
        assert_eq!(second, Ok(Followed::Back), "{wants_here}");
    }
}

#[tokio::test(start_paused = true)]
async fn an_old_claude_code_that_will_not_read_outside_is_kept_on_record() {
    let (here, there) = pair(false);
    both_control(&here, &there);
    powers(&there, false, true, true);
    there.agent().version = "2.1.200";
    let moved = go(&here, &Wire::new(&there, None), false).await;
    assert_eq!(moved, Moved::Arrived(Arrival::Awake));
    assert_eq!(opened_with(&there), (false, false));
    let known = there.arrivals.ledger().all().unwrap().remove(0);
    let why = Some(WhyLeftOut::ClaudeCodeWontRead);
    assert_eq!(
        (known.left_out.why, known.left_out.reads_outside),
        (why, true)
    );
}

#[tokio::test(start_paused = true)]
async fn cancelling_before_the_box_never_opens_it_and_says_cancelled() {
    for brings in [false, true] {
        for refuses in [false, true] {
            let (here, there) = pair(brings);
            let mut wire = Wire::new(&there, None);
            wire.cancels_at = Some(0);
            wire.refuses_the_box = refuses.then_some(Lost::NotConfirmed);
            let moved = go(&here, &wire, brings).await;
            assert_eq!(moved, Moved::Stayed(Because::Cancelled));
            assert_eq!((here.did("stop"), there.did("stop")), (0, 0));
            assert_eq!(wire.steps(), usize::from(!brings));
            check(&here, &there, moved, brings, "before");
        }
    }
    let (here, there) = pair(false);
    let wire = Wire::new(&there, None);
    let has_stopped = || here.did("stop") > 0;
    let errand = Errand {
        told: &|_, _| {},
        is_cancelled: &has_stopped,
        opens_without: &|_| {},
        big: BIG,
        goes_big: &|_| Box::pin(std::future::ready(Ok(()))),
        code: None,
    };
    let moved = here.hands.send_away(&wire, AGENT, landing(), errand).await;
    assert_eq!(moved, Moved::Stayed(Because::Cancelled));
    assert_eq!((here.did("stop"), wire.steps()), (1, 1));
    check(&here, &there, moved, false, "after it stopped");
}

#[tokio::test(start_paused = true)]
async fn a_big_talk_without_a_direct_way_goes_only_with_a_yes() {
    let no = [Because::Cancelled, Because::NoAnswer];
    let cut = [Lost::Line, Lost::Forgotten, Lost::JoinAgain];
    let mut cases = vec![
        (BIG + 1, Ok(false), Ok(()), 1, None),
        (BIG + 1, Ok(true), Err(no[0]), 0, None),
        (BIG / 2, Ok(false), Err(no[0]), 0, None),
    ];
    cases.extend(no.map(|why| (BIG + 1, Ok(false), Err(why), 1, Some(why))));
    cases.extend(cut.map(|why| (BIG + 1, Err(why), Ok(()), 0, Some(why.into()))));
    for brings in [false, true] {
        for (size, is_direct, says, times, stays) in cases.clone() {
            let (here, there) = pair(brings);
            let (from, to) = if brings {
                (&there, &here)
            } else {
                (&here, &there)
            };
            let line = "a".repeat(usize::try_from(size).unwrap());
            fs::write(talk_of(&from.place), format!("{line}\n")).unwrap();
            let mut wire = Wire::new(&there, None);
            (wire.is_direct, wire.says) = (is_direct, says);
            let moved = go(&here, &wire, brings).await;
            let asked = wire.asked_big.lock().unwrap().clone();
            assert_eq!(asked.len(), times);
            assert!(asked.iter().all(|bytes| *bytes > BIG));
            let expected = stays.map_or(Moved::Arrived(Arrival::Awake), Moved::Stayed);
            assert_eq!(moved, expected, "{brings} {size} {is_direct:?} {says:?}");
            assert_eq!((awake(from), awake(to)), (stays.is_some(), stays.is_none()));
            let holder = if stays.is_some() { from } else { to };
            let kept = fs::metadata(talk_of(&holder.place)).unwrap().len();
            assert_eq!(kept, size + 1);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn one_cut_at_any_step_but_the_order_still_arrives() {
    for brings in [false, true] {
        let (here, there) = pair(brings);
        let whole = Wire::new(&there, None);
        assert_eq!(
            go(&here, &whole, brings).await,
            Moved::Arrived(Arrival::Awake)
        );
        for step in 0..whole.steps() {
            for fault in [Fault::Request, Fault::Answer] {
                let (here, there) = pair(brings);
                let wire = Wire::new(&there, Some((step, fault)));
                let moved = go(&here, &wire, brings).await;
                let is_the_order = step == usize::from(!brings);
                let end = if is_the_order {
                    Moved::Stayed(Because::LineLost)
                } else {
                    Moved::Arrived(Arrival::Awake)
                };
                let place = format!("{brings} {step} {fault:?}");
                assert_eq!(moved, end, "{place}");
                check(&here, &there, moved, brings, &place);
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn forgetting_the_other_brings_the_agent_back_unless_it_may_be_awake_there() {
    for brings in [false, true] {
        let (here, there) = pair(brings);
        let whole = Wire::new(&there, None);
        go(&here, &whole, brings).await;
        let last = whole.steps() - 1;
        for step in 0..=last {
            let (here, there) = pair(brings);
            let wire = Wire::new(&there, Some((step, Fault::ForgottenFrom)));
            let moved = go(&here, &wire, brings).await;
            let is_awake_here = awake(&here);
            if step < last {
                assert_eq!(moved, Moved::Stayed(Because::Forgotten), "{brings} {step}");
                assert_eq!(is_awake_here, !brings, "{brings} {step}");
                assert!(!brings || !awake(&there) || step <= 1);
            } else if brings {
                assert_eq!(
                    (moved, is_awake_here),
                    (Moved::Arrived(Arrival::Awake), true)
                );
            } else {
                assert_eq!(moved, Moved::Unsettled(Because::Forgotten));
                assert!(!is_awake_here && !awake(&there));
                let on = here.hands.turn_on_here_anyway(AGENT).await;
                assert!(on.is_ok() && awake(&here), "{on:?}");
            }
        }
    }
}

async fn both_told(brings: bool) -> (There, There, CrossingId) {
    let (here, there) = two_awake(brings).await;
    here.hands.is_here(MAC);
    there.hands.is_here(THERE);
    let ends = here.hands.settle(&Wire::new(&there, None)).await;
    assert_eq!(ends[0].1, Moved::Unsettled(Because::TwoAwake));
    let id = ends[0].0.clone();
    for side in [&here, &there] {
        assert_eq!(one_card(side).await, Some(May::Choose), "{brings}");
    }
    (here, there, id)
}

async fn one_card(side: &There) -> Option<May> {
    let stuck = side.hands.stuck().await.unwrap();
    assert!(stuck.len() < 2, "{stuck:?}");
    stuck.first().map(|one| one.may)
}

fn back<'a>(here: &'a There, fault: Option<(usize, Fault)>) -> Wire<'a> {
    let mut wire = Wire::new(here, fault);
    wire.ids = [THERE, MAC];
    wire
}

fn sleeps(side: &There) {
    side.agent().status = None;
}

async fn lost(loser: &There, far: &Wire<'_>, id: &CrossingId) {
    let claim = loser.hands.claims(far, id, true).await.ok().unwrap();
    loser.hands.stops_here(&claim).await.unwrap();
    let patience = std::time::Duration::from_secs(15);
    let ended = loser.hands.settle_after_choosing(far, &claim, patience);
    assert!(!matches!(ended.await.unwrap(), Moved::Unsettled(_)));
}

#[tokio::test(start_paused = true)]
async fn the_person_chooses_who_stays_and_the_other_stops_and_is_locked() {
    for brings in [false, true] {
        for stays_there in [false, true] {
            let case = format!("{brings} {stays_there}");
            let (here, there, id) = both_told(brings).await;
            let (loser, winner) = if stays_there {
                (&here, &there)
            } else {
                (&there, &here)
            };
            let far = if stays_there {
                Wire::new(&there, None)
            } else {
                back(&here, None)
            };
            let talk = fs::read(talk_of(&loser.place)).unwrap();
            lost(loser, &far, &id).await;
            assert!(!awake(loser) && awake(winner), "{case}");
            assert!(!loser.agent().is_listed, "{case}");
            assert_eq!(loser.say().await, Outcome::NotDone(Why::Moving), "{case}");
            assert_ne!(winner.say().await, Outcome::NotDone(Why::Moving), "{case}");
            assert_eq!(fs::read(talk_of(&loser.place)).unwrap(), talk, "{case}");
            for side in [loser, winner] {
                assert_eq!(one_card(side).await, None, "{case}");
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn with_both_stopped_either_side_turns_it_on_and_locks_the_other() {
    for brings in [false, true] {
        for loser_wants in [false, true] {
            for fault in [None, Some((0, Fault::Answer)), Some((1, Fault::Answer))] {
                let case = format!("{brings} {loser_wants} {fault:?}");
                let (here, there, id) = both_told(brings).await;
                lost(&here, &Wire::new(&there, None), &id).await;
                sleeps(&there);
                here.hands
                    .asks_how_it_stands(&Wire::new(&there, None))
                    .await;
                for side in [&here, &there] {
                    assert_eq!(one_card(side).await, Some(May::TakeBack), "{case}");
                }
                let (wants, other) = if loser_wants {
                    (&here, &there)
                } else {
                    (&there, &here)
                };
                let far = if loser_wants {
                    Wire::new(&there, fault)
                } else {
                    back(&here, fault)
                };
                let on = wants.hands.takes_back(&far, &id, PATIENCE).await;
                assert_eq!(on, Ok(Followed::Back), "{case}");
                assert!(awake(wants) && !awake(other), "{case}");
                let to_wants = if loser_wants {
                    back(&here, None)
                } else {
                    Wire::new(&there, None)
                };
                let again = other.hands.takes_back(&to_wants, &id, PATIENCE).await;
                let refused = Err(Because::Refused(Why::StillRunning));
                assert_eq!(again, refused, "{case}");
                assert!(!awake(other), "{case}");
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn both_pressing_at_once_never_leaves_two_and_never_stops_both() {
    for brings in [false, true] {
        let (here, there, id) = both_told(brings).await;
        lost(&here, &Wire::new(&there, None), &id).await;
        sleeps(&there);
        let (forth, back) = (Wire::new(&there, None), back(&here, None));
        let (one, other) = tokio::join!(
            here.hands.takes_back(&forth, &id, PATIENCE),
            there.hands.takes_back(&back, &id, PATIENCE)
        );
        assert!(one.is_ok() != other.is_ok(), "{brings}: {one:?} {other:?}");
        assert!(awake(&here) != awake(&there), "{brings}");
    }
    for brings in [false, true] {
        for stays_there in [[true, true], [false, false], [true, false]] {
            let (here, there, id) = both_told(brings).await;
            let (forth, back) = (Wire::new(&there, None), back(&here, None));
            let (one, other) = tokio::join!(
                here.hands.claims(&forth, &id, stays_there[0]),
                there.hands.claims(&back, &id, stays_there[1])
            );
            let case = format!("{brings} {stays_there:?}");
            assert!(one.is_ok() != other.is_ok(), "{case}");
            drop((one, other));
            let again = here.hands.claims(&forth, &id, true).await;
            assert!(again.is_ok(), "{case}: a wish that ended still stands");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_wish_that_was_given_up_stops_nobody() {
    let (here, there, id) = both_told(false).await;
    let forth = Wire::new(&there, None);
    let claim = here.hands.claims(&forth, &id, true).await.ok().unwrap();
    let asked = Following::Choose {
        crossing: id.clone(),
        stays_there: false,
    };
    let refused = Outcome::NotDone(Why::OneAtATime);
    assert_eq!(here.follow(THERE, &asked).await, refused);
    held(&here.hands.0.wanting).clear();
    assert_eq!(here.hands.stops_here(&claim).await, Err(Why::OneAtATime));
    assert!(awake(&here) && awake(&there));
}

#[tokio::test(start_paused = true)]
async fn an_ordinary_move_never_gives_way_and_has_no_card() {
    for brings in [false, true] {
        let (here, there) = pair(brings);
        let wire = Wire::new(&there, None);
        go(&here, &wire, brings).await;
        let (from, to, asks) = if brings {
            (&there, &here, THERE)
        } else {
            (&here, &there, MAC)
        };
        let id = from.arrivals.ledger().all().unwrap().remove(0).id;
        sleeps(to);
        let asked = Following::Choose {
            crossing: id.clone(),
            stays_there: false,
        };
        let closed = Outcome::NotDone(Why::CrossingClosed);
        assert_eq!(to.follow(asks, &asked).await, closed);
        let on = here.hands.takes_back(&wire, &id, PATIENCE).await;
        assert_eq!(on, Err(Because::Refused(Why::CrossingClosed)));
        for side in [&here, &there] {
            assert_eq!(one_card(side).await, None);
        }
        let state = from.place.0.join("KiwiBridge");
        let written = std::process::Command::new("grep")
            .args(["-rl", "\"two\""])
            .arg(state)
            .output();
        assert!(written.unwrap().stdout.is_empty(), "{brings}");
    }
}

#[tokio::test(start_paused = true)]
async fn one_that_went_on_to_a_third_computer_is_never_turned_on_here() {
    let (here, there, id) = both_told(false).await;
    lost(&here, &Wire::new(&there, None), &id).await;
    let later = CrossingId::new(&"c".repeat(32)).unwrap();
    let ledger = there.arrivals.ledger();
    let third = MachineId::new([3; 32]);
    let gone = crate::crossing::ledger::Stopped {
        process: None,
        code: crate::crossing::ledger::Code::AllSent,
        stood: None,
    };
    ledger
        .paused(&later, third, AGENT, gone, now() + 1)
        .unwrap();
    ledger.back(&later, third, None, now() + 1).unwrap();
    sleeps(&there);
    let on = here
        .hands
        .takes_back(&Wire::new(&there, None), &id, PATIENCE)
        .await;
    assert_eq!(on, Err(Because::Refused(Why::WentElsewhere)));
    assert!(!awake(&here));
    assert_eq!(one_card(&here).await, None);
}

#[tokio::test(start_paused = true)]
async fn only_one_knowing_there_were_two_is_enough_once_the_line_is_back() {
    for brings in [false, true] {
        let (here, there) = two_awake(brings).await;
        here.hands.is_here(MAC);
        there.hands.is_here(THERE);
        for side in [&here, &there] {
            sleeps(side);
        }
        let cut = Wire::new(&there, Some((1, Fault::AllFrom)));
        here.hands.settle(&cut).await;
        here.hands.settle(&Wire::new(&there, None)).await;
        there.hands.settle(&back(&here, None)).await;
        here.hands
            .asks_how_it_stands(&Wire::new(&there, None))
            .await;
        there.hands.asks_how_it_stands(&back(&here, None)).await;
        for side in [&here, &there] {
            assert_eq!(one_card(side).await, Some(May::TakeBack), "{brings}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn without_an_answer_the_person_is_warned_and_still_decides() {
    let (here, there, id) = both_told(false).await;
    lost(&here, &Wire::new(&there, None), &id).await;
    sleeps(&there);
    here.hands
        .asks_how_it_stands(&Wire::new(&there, None))
        .await;
    let off = Wire::new(&there, Some((0, Fault::AllFrom)));
    assert_eq!(
        here.hands.takes_back(&off, &id, PATIENCE).await,
        Err(Because::LineLost)
    );
    assert!(!awake(&here));
    here.hands.has_no_answer(&id);
    assert_eq!(one_card(&here).await, Some(May::TurnOnAnyway));
    let on = here.hands.turn_on_here(&id, May::TurnOnAnyway).await;
    assert_eq!(on, Ok(Followed::Back));
    assert!(awake(&here));
}

#[tokio::test(start_paused = true)]
async fn the_one_who_stayed_can_move_there_and_the_other_talk_is_kept() {
    for brings in [false, true] {
        let (here, there, id) = both_told(brings).await;
        lost(&here, &Wire::new(&there, None), &id).await;
        for (side, words) in [(&here, "a\nhere\n"), (&there, "a\nthere\n")] {
            fs::write(talk_of(&side.place), words).unwrap();
        }
        here.place.with_choices();
        let moved = go(&there, &back(&here, None), false).await;
        assert_eq!(moved, Moved::Arrived(Arrival::Awake), "{brings}");
        assert!(awake(&here) && !awake(&there), "{brings}");
        let talk = fs::read_to_string(talk_of(&here.place)).unwrap();
        assert_eq!(talk, "a\nthere\n", "{brings}");
        let kept = here.hands.kept_aside().unwrap();
        assert_eq!((kept.len(), &kept[0].commit), (1, &None), "{brings}");
        let folder = std::path::Path::new(&kept[0].folder);
        assert!(folder.to_str().unwrap().contains("conversas-guardadas"));
        let words = fs::read_to_string(folder.join("talk.jsonl")).unwrap();
        assert_eq!(words, "a\nhere\n", "{brings}");
    }
}

impl CoreHands {
    pub(crate) async fn is_busy_for(&self, time: Duration) {
        let _turn = self.0.changing.lock().await;
        tokio::time::sleep(time).await;
    }
}

fn listed() -> BTreeSet<MachineId> {
    BTreeSet::from([MAC])
}

fn is_kept(there: &There, before: &[u8]) {
    let talk = std::fs::read(super::moving::talk_of(&there.place)).unwrap();
    assert_eq!(talk, before, "the talk stays as it was");
}

#[tokio::test(start_paused = true)]
async fn one_arriving_holds_the_start_over_between_two_pieces_and_not_once_it_stopped() {
    let (from, to) = (There::new(), receiver());
    let before = std::fs::read(super::moving::talk_of(&from.place)).unwrap();
    assert_eq!(to.hands.may_start_over(None, &listed()), Some(Vec::new()));
    let taking = Taking {
        crossing: super::moving::id('a'),
        agent: AGENT.to_owned(),
        total: from.left('a').await,
        landing: landing(),
    };
    let take = serde_json::to_string(&Moving::Take(taking)).unwrap();
    let took = to.hands.act(MAC, Action::Move, &take, &|| true).await;
    assert_eq!(took, Outcome::Followed(Followed::Have(0)));
    let way = to.hands.in_the_way(&listed());
    assert!(way.is_one_going, "nothing runs between two pieces");
    assert_eq!(to.hands.may_start_over(None, &listed()), None);
    assert_eq!(to.hands.may_start_over(Some(&way.seen()), &listed()), None);
    let later = now() + MAY_STILL_GO + 5;
    assert_eq!(
        to.hands.may_start_over_at(None, &listed(), later),
        Some(Vec::new())
    );
    is_kept(&from, &before);
}

#[tokio::test(start_paused = true)]
async fn one_paused_holds_the_start_over_until_the_person_says_so_and_comes_back_alone() {
    let there = There::new();
    let before = std::fs::read(super::moving::talk_of(&there.place)).unwrap();
    let ledger = there.arrivals.ledger();
    let id = super::moving::id('a');
    let stopped = super::moving::stopped(crate::crossing::ledger::Code::AllSent);
    ledger.paused(&id, MAC, AGENT, stopped, 100).unwrap();
    there.agent().status = None;
    let old = now() + 30 * MAY_STILL_GO;
    assert_eq!(there.hands.may_start_over(None, &listed()), None);
    assert_eq!(there.hands.may_start_over_at(None, &listed(), old), None);
    let seen = there.hands.in_the_way(&listed()).seen();
    let goes = there.hands.may_start_over(Some(&seen), &listed());
    assert_eq!(goes, Some(vec![id.clone()]));
    lets_go(&there, &[id]);
    assert_eq!(there.phase('a'), Some(Phase::Paused));
    there.hands.turn_on_what_never_left().await;
    assert_eq!(there.phase('a'), Some(Phase::Back));
    assert_eq!(there.did("--resume"), 1);
    is_kept(&there, &before);
}

fn lets_go(there: &There, ids: &[CrossingId]) {
    let list = there.place.0.join("list");
    std::fs::create_dir_all(&list).unwrap();
    let text = serde_json::to_vec(ids).unwrap();
    std::fs::write(list.join("let-go"), text).unwrap();
    crate::hands::starting::let_go_what_was_left(&there.arrivals, &list);
    assert!(!list.join("let-go").exists());
}

#[tokio::test(start_paused = true)]
async fn one_sent_long_ago_is_let_go_by_the_person_and_hears_messages_once_opened_by_hand() {
    let there = There::new();
    there.left('a').await;
    let before = std::fs::read(super::moving::talk_of(&there.place)).unwrap();
    let id = super::moving::id('a');
    assert!(there.hands.in_the_way(&listed()).is_one_going);
    there.started('a', now() - 2 * MAY_STILL_GO);
    let piece = there.hands.piece(MAC, &id, 0).await;
    assert!(piece.is_ok(), "a big one is still leaving");
    let way = there.hands.in_the_way(&listed());
    assert!(way.is_one_going);
    assert_eq!(
        there.hands.may_start_over(Some(&way.seen()), &listed()),
        None
    );

    let later = now() + MAY_STILL_GO + 5;
    assert_eq!(there.hands.may_start_over_at(None, &listed(), later), None);
    let seen = there.hands.in_the_way_at(&listed(), later).seen();
    let goes = there.hands.may_start_over_at(Some(&seen), &listed(), later);
    assert_eq!(goes, Some(vec![id.clone()]));
    assert_eq!(
        there
            .hands
            .may_start_over_at(Some("another"), &listed(), later),
        None
    );
    assert_eq!(there.say().await, super::moving::not(Why::Moving));
    for _ in 0..2 {
        lets_go(&there, std::slice::from_ref(&id));
        assert_eq!(there.phase('a'), Some(Phase::Back));
    }
    assert!(!there.arrivals.leaving_of(&id).exists());
    assert_eq!(there.did("--resume"), 0, "it may be open in the other");
    assert_eq!(
        there.hands.may_start_over_at(None, &listed(), later),
        Some(Vec::new())
    );
    is_kept(&there, &before);
    there.agent().is_listed = true;
    there.agent().status = Some("idle");
    assert_ne!(there.say().await, super::moving::not(Why::Moving));
}

#[tokio::test(start_paused = true)]
async fn one_that_cannot_be_read_holds_the_start_over_until_the_person_says_so() {
    let there = There::new();
    there.left('a').await;
    let state = there.arrivals.ledger().folder_of(&super::moving::id('a'));
    std::fs::write(state.join("state.json"), "{").unwrap();
    let way = there.hands.in_the_way(&listed());
    assert!(way.is_one_unread && !way.is_one_going && way.left.is_empty());
    assert_eq!(there.hands.may_start_over(None, &listed()), None);
    let goes = there.hands.may_start_over(Some(&way.seen()), &listed());
    assert_eq!(goes, Some(Vec::new()));
}

#[tokio::test(start_paused = true)]
async fn what_the_other_was_not_told_holds_the_start_over_until_told_or_forgotten() {
    for phase in ["dead", "arrived", "back", "waking", "asked"] {
        let (to, id) = (receiver(), super::moving::id('a'));
        let ledger = to.arrivals.ledger();
        ledger.asking(&id, MAC, AGENT, landing(), now()).unwrap();
        if phase == "dead" {
            to.arrivals.fate(&id, MAC, AGENT, now()).unwrap();
        } else {
            to.says('a', "phase", phase.into());
            to.says('a', "backBy", "thePerson".into());
        }
        assert!(to.hands.in_the_way(&listed()).is_one_going, "{phase}");
        to.started('a', now() - 2 * MAY_STILL_GO);
        assert!(ledger.get(&id).unwrap().unwrap().is_open());
        assert_eq!(to.hands.may_start_over(None, &listed()), None, "{phase}");
        let seen = to.hands.in_the_way(&listed()).seen();
        let goes = to.hands.may_start_over(Some(&seen), &listed());
        assert_eq!(goes, Some(vec![id.clone()]), "{phase}");
        lets_go(&to, std::slice::from_ref(&id));
        assert!(
            ledger.get(&id).unwrap().unwrap().is_open(),
            "only one that left"
        );

        let nobody = BTreeSet::new();
        let goes = to.hands.may_start_over(None, &nobody);
        assert_eq!(goes, Some(Vec::new()), "{phase}: nobody is left to tell");
        ledger.told(&id).unwrap();
        let goes = to.hands.may_start_over(None, &listed());
        assert_eq!(goes, Some(Vec::new()), "{phase}: told");
    }
}

#[tokio::test(start_paused = true)]
async fn one_that_left_or_still_comes_holds_the_start_over_even_with_the_other_forgotten() {
    let nobody = BTreeSet::new();
    let there = There::new();
    there.left('a').await;
    let later = now() + MAY_STILL_GO + 5;
    assert!(there.hands.in_the_way(&nobody).is_one_going);
    assert_eq!(there.hands.may_start_over_at(None, &nobody, later), None);
    let (to, id) = (receiver(), super::moving::id('a'));
    let ledger = to.arrivals.ledger();
    ledger.asking(&id, MAC, AGENT, landing(), now()).unwrap();
    assert!(to.hands.in_the_way(&nobody).is_one_going);
    to.arrivals.forget(MAC, now()).unwrap();
    let goes = to.hands.may_start_over(None, &nobody);
    assert_eq!(goes, Some(Vec::new()), "forgetting lets it go at once");
}

#[tokio::test(start_paused = true)]
async fn one_that_comes_slowly_keeps_this_computer_awake_and_one_left_halfway_does_not() {
    let (to, id) = (receiver(), super::moving::id('a'));
    let ledger = to.arrivals.ledger();
    ledger.asking(&id, MAC, AGENT, landing(), now()).unwrap();
    to.says('a', "phase", "receiving".into());
    to.started('a', now() - 2 * MAY_STILL_GO);
    let core = &to.hands.0;
    assert_eq!(core.guests_at(now()).await.ok(), Some(0), "nothing came");
    std::fs::write(ledger.folder_of(&id).join("parts"), "a").unwrap();
    assert_eq!(core.guests_at(now()).await.ok(), Some(1), "a piece came");
    let later = now() + MAY_STILL_GO + 5;
    assert_eq!(core.guests_at(later).await.ok(), Some(0), "it stopped");
}
