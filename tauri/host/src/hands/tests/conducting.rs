use super::moving::{AGENT, There, talk_of};
use super::receiving::{landing, receiver};
use super::*;
use crate::crossing::ledger::Phase;

const THERE: MachineId = OTHER;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    Request,
    Answer,
    AnswerAndAllAfter,
}

struct Wire<'a> {
    there: &'a There,
    fault: Option<(usize, Fault)>,
    refuses_the_box: bool,
    step: AtomicU64,
}

impl<'a> Wire<'a> {
    fn new(there: &'a There, fault: Option<(usize, Fault)>) -> Self {
        Self {
            there,
            fault,
            refuses_the_box: false,
            step: AtomicU64::new(0),
        }
    }

    async fn carry<T>(&self, work: impl Future<Output = T>) -> Result<T, Lost> {
        let step = usize::try_from(self.step.fetch_add(1, Ordering::Relaxed)).unwrap();
        match self.fault {
            Some((at, Fault::Request)) if at == step => Err(Lost::Line),
            Some((at, Fault::AnswerAndAllAfter)) if at < step => Err(Lost::Line),
            Some((at, Fault::Answer | Fault::AnswerAndAllAfter)) if at == step => {
                work.await;
                Err(Lost::Line)
            }
            _ => Ok(work.await),
        }
    }

    fn steps(&self) -> usize {
        usize::try_from(self.step.load(Ordering::Relaxed)).unwrap()
    }
}

impl Far for Wire<'_> {
    fn machine(&self) -> MachineId {
        THERE
    }

    async fn begin(&self, moving: &Moving) -> Result<Outcome, Lost> {
        if self.refuses_the_box {
            return Err(Lost::NotConfirmed);
        }
        let data = serde_json::to_string(moving).unwrap();
        let hands = &self.there.hands;
        self.carry(hands.act(MAC, Action::Move, &data, &|| true))
            .await
    }

    async fn follow(&self, following: &Following) -> Result<Outcome, Lost> {
        self.carry(self.there.follow(MAC, following)).await
    }

    async fn piece(&self, crossing: &CrossingId, at: u64) -> Result<Result<Vec<u8>, Why>, Lost> {
        self.carry(self.there.hands.piece(MAC, crossing, at)).await
    }

    async fn give_piece(
        &self,
        crossing: &CrossingId,
        at: u64,
        piece: &[u8],
    ) -> Result<Result<u64, Why>, Lost> {
        let kept = self.there.hands.keep(MAC, crossing, at, piece.to_vec());
        self.carry(kept).await
    }
}

async fn go(here: &There, wire: &Wire<'_>, brings: bool) -> Moved {
    let told = |_, _| {};
    if brings {
        let hands = &here.hands;
        hands.bring_here(wire, AGENT, landing(), &told).await
    } else {
        let hands = &here.hands;
        hands.send_away(wire, AGENT, landing(), &told).await
    }
}

fn pair(brings: bool) -> (There, There) {
    if brings {
        (receiver(), There::new())
    } else {
        (There::new(), receiver())
    }
}

fn awake(there: &There) -> bool {
    there.agent().status.is_some()
}

fn check(here: &There, there: &There, moved: Moved, brings: bool, case: &str) {
    let (from, to) = if brings { (there, here) } else { (here, there) };
    let awake = (awake(from), awake(to));
    match moved {
        Moved::Arrived(Arrival::Awake) => assert_eq!(awake, (false, true), "{case}"),
        Moved::Stayed(_) => assert_eq!(awake, (true, false), "{case}"),
        Moved::Unsettled(_) => assert_ne!(awake, (true, true), "{case}"),
        Moved::Arrived(_) => panic!("{case}: {moved:?}"),
    }
    let holder = if awake.1 { to } else { from };
    let talk = fs::read_to_string(talk_of(&holder.place));
    assert_eq!(talk.unwrap(), "a\n", "{case}");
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
async fn a_box_that_is_cancelled_leaves_the_agent_where_it_was() {
    for brings in [false, true] {
        let (here, there) = pair(brings);
        let mut wire = Wire::new(&there, None);
        wire.refuses_the_box = true;
        let moved = go(&here, &wire, brings).await;
        assert_eq!(moved, Moved::Stayed(Because::NotConfirmed));
        check(&here, &there, moved, brings, "cancelled");
    }
}

#[tokio::test(start_paused = true)]
async fn bringing_never_skips_permissions_and_needs_no_mark_from_outside() {
    for (preset, moved) in [
        (r#""skipPermissions":false"#, Moved::Arrived(Arrival::Awake)),
        (
            r#""skipPermissions":true"#,
            Moved::Stayed(Because::Refused(Why::PresetSkipsPermissions)),
        ),
    ] {
        let (here, there) = pair(true);
        let file = here.place.0.join("KiwiBridge").join("presets.json");
        let text = fs::read_to_string(&file).unwrap();
        let text = text.replace(r#""skipPermissions":false"#, preset);
        let text = text.replace(r#""openFromOutside":true"#, r#""openFromOutside":false"#);
        fs::write(&file, text).unwrap();
        let wire = Wire::new(&there, None);
        assert_eq!(go(&here, &wire, true).await, moved);
        assert_eq!(
            there.did("stop"),
            usize::from(moved == Moved::Arrived(Arrival::Awake))
        );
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
