use super::*;
use crate::crossing::ledger::{CrossingId, LeftOut};

const THERE: MachineId = MachineId::new([2; 32]);
const B1: &str = "4c86d518-b982-4015-a022-6f47f914e501";
const B2: &str = "4c86d518-b982-4015-a022-6f47f914e502";

fn crossing(agent: &str, phase: Phase, since: u64) -> Crossing {
    Crossing {
        id: CrossingId::new(&format!("{since:032x}")).unwrap(),
        with: THERE,
        agent: agent.to_owned(),
        total: None,
        phase,
        since,
        is_asleep: false,
        has_woken: false,
        back_by: None,
        process: None,
        code: None,
        landing: None,
        is_brought: false,
        is_told: false,
        stood: None,
        left_out: LeftOut::default(),
        kept_aside: None,
        has_code: false,
        two: None,
        kept_talk: None,
    }
}

fn names(all: &[&str]) -> BTreeSet<String> {
    all.iter().map(|one| (*one).to_owned()).collect()
}

#[test]
fn one_counts_from_the_moment_it_comes_and_not_while_it_only_asks() {
    for (phase, coming, here) in [
        (Phase::Asked, 0, 0),
        (Phase::Receiving, 1, 0),
        (Phase::Waking, 1, 0),
        (Phase::Arrived, 0, 1),
        (Phase::Dead, 0, 0),
        (Phase::Paused, 0, 0),
        (Phase::Released, 0, 0),
    ] {
        let came = Came::of(vec![crossing(B1, phase, 1)], |_| true);
        assert_eq!(
            (came.coming.len(), came.here.len()),
            (coming, here),
            "{phase:?}"
        );
    }
}

#[test]
fn one_that_stopped_coming_holds_nothing_and_one_half_awake_counts_only_if_it_lives() {
    let stopped = |phase| Came::of(vec![crossing(B1, phase, 1)], |_| false);
    assert_eq!(stopped(Phase::Receiving), Came::default());
    let waking = stopped(Phase::Waking);
    assert_eq!((waking.coming, waking.here), (names(&[]), names(&[B1])));
}

#[test]
fn one_of_this_computer_that_went_and_came_back_is_not_from_elsewhere() {
    let back = vec![
        crossing(B1, Phase::Arrived, 9),
        crossing(B1, Phase::Released, 3),
    ];
    assert_eq!(Came::of(back, |_| true), Came::default());
    let passed_through = vec![
        crossing(B2, Phase::Arrived, 1),
        crossing(B2, Phase::Released, 3),
        crossing(B2, Phase::Arrived, 9),
    ];
    assert_eq!(Came::of(passed_through, |_| true).here, names(&[B2]));
}

#[test]
fn a_list_that_failed_or_came_short_once_lets_nobody_sleep() {
    let mut count = Count::default();
    assert_eq!(count.next(None), None);
    assert_eq!(count.next(Some(0)), Some(0));
    assert_eq!(count.next(Some(2)), Some(2));
    assert_eq!(count.next(None), None);
    assert_eq!(count.next(Some(0)), None);
    assert_eq!(count.next(Some(2)), None);
    assert_eq!(count.next(Some(0)), None);
    assert_eq!(count.next(None), None);
    assert_eq!(count.next(Some(0)), Some(0));
    assert_eq!(count.next(Some(1)), Some(1));
}
