use std::time::Duration;

use tokio::time::timeout;

use super::*;
use crate::confirm::Role;
use crate::join::tests::{Computer, NOW, joined};

const UNTIL: u64 = NOW + 200;
const MAC: MachineId = MachineId::new([1; 32]);
const WINDOWS: MachineId = MachineId::new([2; 32]);
const STRANGER: MachineId = MachineId::new([3; 32]);

fn a_join() -> Proof {
    joined(
        &Computer::new(Role::Receives),
        &Computer::new(Role::Controls),
    )
    .0
}

fn rung(bell: &Doorbell) -> (Ringing, Of) {
    let may = BTreeSet::from([MAC, WINDOWS]);
    let rings = bell.ring(&a_join(), may, UNTIL).unwrap();
    let of = rings.of;
    (rings, of)
}

fn yes() -> Verdict {
    Verdict::Yes(Signature(vec![7]))
}

#[tokio::test]
async fn only_those_that_may_vouch_see_it_and_only_until_the_end() {
    let bell = Doorbell::default();
    let (rings, of) = rung(&bell);
    let seen = bell.seen_by(MAC, NOW).open.unwrap();
    assert_eq!((seen.of, seen.seconds_left), (of, 200));
    assert_eq!(bell.seen_by(STRANGER, NOW), Petitions::default());
    assert_eq!(bell.seen_by(MAC, UNTIL), Petitions::default());
    let late = bell.hear(MAC, of, yes(), UNTIL).await;
    let strange = bell.hear(STRANGER, of, yes(), NOW).await;
    assert_eq!((late, strange), (Landed::NotThere, Landed::NotThere));
    drop(rings);
    assert_eq!(bell.seen_by(MAC, NOW), Petitions::default());
    assert_eq!(bell.hear(MAC, of, yes(), NOW).await, Landed::NotThere);
}

#[tokio::test]
async fn the_first_answer_counts_even_a_no_and_the_other_learns_it() {
    for first in [yes(), Verdict::No(NotVouched::SaidNo)] {
        let bell = Doorbell::default();
        let (mut rings, of) = rung(&bell);
        let here = async {
            if rings.answer().await.is_ok() {
                rings.is_answered();
            }
        };
        let (of_mac, of_windows, ()) = tokio::join!(
            bell.hear(MAC, of, first, NOW),
            bell.hear(WINDOWS, of, yes(), NOW),
            here
        );
        drop(rings);
        assert_eq!(of_mac, Landed::Taken);
        assert_eq!(of_windows, Landed::Elsewhere);
        assert_eq!(bell.hear(MAC, of, yes(), NOW).await, Landed::Taken);
        assert!(bell.seen_by(MAC, NOW).answered.is_empty(), "it was this");
        let [left] = bell.seen_by(WINDOWS, NOW).answered.try_into().unwrap();
        assert_eq!((left.of, left.seconds_left), (of, 200));
        assert!(bell.seen_by(WINDOWS, UNTIL).answered.is_empty());
        let (_again, newer) = rung(&bell);
        assert_eq!(bell.seen_by(WINDOWS, NOW).open.unwrap().of, newer);
    }
}

#[tokio::test]
async fn a_yes_that_does_not_hold_is_refused_and_another_may_still_come() {
    let bell = Doorbell::default();
    let (mut rings, of) = rung(&bell);
    let here = async {
        rings.answer().await.unwrap();
        let good = async {
            let vouch = rings.answer().await;
            rings.is_answered();
            vouch
        };
        let (next, landed) = tokio::join!(good, bell.hear(WINDOWS, of, yes(), NOW));
        assert_eq!(landed, Landed::Taken);
        next
    };
    let both = async { tokio::join!(bell.hear(MAC, of, yes(), NOW), here) };
    let (landed, vouch) = timeout(Duration::from_secs(5), both).await.unwrap();
    assert_eq!((landed, vouch.unwrap().by), (Landed::Refused, WINDOWS));
}

#[tokio::test]
async fn one_with_no_tries_left_stops_seeing_it_and_all_of_them_end_it() {
    let bell = Doorbell::default();
    let (mut rings, of) = rung(&bell);
    let none_left = || Verdict::No(NotVouched::TooManyTries);
    let soon = Duration::from_millis(50);
    assert_eq!(bell.hear(MAC, of, none_left(), NOW).await, Landed::Taken);
    assert_eq!(bell.seen_by(MAC, NOW).open, None);
    assert!(bell.seen_by(WINDOWS, NOW).open.is_some());
    assert!(timeout(soon, rings.answer()).await.is_err());
    let (landed, ended) = tokio::join!(bell.hear(WINDOWS, of, none_left(), NOW), rings.answer());
    assert_eq!(landed, Landed::Taken);
    assert_eq!(ended, Err(NotVouched::TooManyTries));
}
