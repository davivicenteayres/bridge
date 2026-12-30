use tokio::sync::watch;
use tokio::time::timeout;

use super::*;
use crate::account::{Done, Why};
use crate::order::Base64Bytes;
use crate::roads::Addresses;
use crate::roster::{KeptProof, TRIES_A_DAY};
use crate::vouching::giving::{Vouches, Ways};
use crate::vouching::going::GoesWith;
use crate::vouching::{
    Doorbell, Landed, NotVouched, Petition, Petitions, Ringing, Verdict, VouchAsked,
};

const SOON: Duration = Duration::from_secs(20);

struct Bench {
    mac: Side,
    server: Side,
    clock: Arc<AtomicU64>,
    vouches: Arc<Vouches<Locker>>,
    told: watch::Receiver<Vec<VouchAsked>>,
    watched: watch::Sender<bool>,
    in_sight: watch::Sender<bool>,
}

async fn bench() -> Bench {
    let computers = [computer(), computer_that(Role::Receives)];
    let pair = pair_of(computers, true, |it| Box::pin(at_home(it))).await;
    let Pair {
        sides: [mac, server],
        clock,
    } = pair;
    mac.goes_to_meet(&server).await.unwrap();
    let (watched, in_sight) = (watch::Sender::new(true), watch::Sender::new(true));
    let addresses = Addresses::default();
    addresses.put(server.keys.identity(), server.address.clone());
    let ways = Ways {
        endpoint: mac.endpoint.clone(),
        relays: Vec::new(),
        addresses,
        bridges: mac.bridges.clone(),
    };
    let goes_with = GoesWith::at(&mac.folder.0);
    mac.host.keep_who_goes_with(Arc::clone(&goes_with)).await;
    let seconds = Arc::clone(&clock);
    let now = Box::new(move || seconds.load(Ordering::Relaxed));
    let list = Arc::clone(&mac.list);
    let vouches = Vouches::new(ways, list, goes_with, &mac.folder.0, now);
    let (tells, told) = watch::channel(Vec::new());
    let keeps = Arc::clone(&vouches).keep(watched.subscribe(), in_sight.subscribe(), move |it| {
        if let ToBridge::VouchAsked(all) = it {
            tells.send_replace(all);
        }
    });
    tokio::spawn(keeps);
    Bench {
        mac,
        server,
        clock,
        vouches,
        told,
        watched,
        in_sight,
    }
}

impl Bench {
    fn rings(&self, new: &Computer) -> (Ringing, Proof) {
        let proof = joined(&self.server.keys.0, new).0;
        (self.rings_with(&proof), proof)
    }

    fn rings_with(&self, proof: &Proof) -> Ringing {
        let may = BTreeSet::from([self.mac.keys.identity()]);
        let until = self.clock.load(Ordering::Relaxed) + 200;
        self.bell().ring(proof, may, until).unwrap()
    }

    fn bell(&self) -> Doorbell {
        self.server.host.bell()
    }

    async fn shows(&mut self, what: impl Fn(&[VouchAsked]) -> bool) -> Vec<VouchAsked> {
        let shown = self.told.wait_for(|it| what(it));
        timeout(SOON, shown).await.unwrap().unwrap().clone()
    }

    async fn shows_one(&mut self) -> VouchAsked {
        let all = self.shows(|it| it.len() == 1).await;
        all[0]
    }
}

fn new_one() -> Computer {
    Computer::new(Role::Controls)
}

#[tokio::test]
async fn the_number_of_the_new_one_typed_here_signs_a_yes_the_server_takes() {
    let mut bench = bench().await;
    let (mut rings, proof) = bench.rings(&new_one());
    let asked = bench.shows_one().await;
    assert_eq!(asked.on, bench.server.keys.identity());
    assert_eq!((asked.seconds_left, asked.answered), (200, false));
    assert_eq!(asked.joins, None, "it is not on the list here");
    let number = proof.shown_there();
    let list = Arc::clone(&bench.server.list);
    let server = async {
        let vouch = rings.answer().await.unwrap();
        assert!(list.lock().unwrap().is_vouched(&proof, &vouch));
        rings.is_answered();
    };
    let gives = bench.vouches.give(asked.request, Some(&number), 1);
    let (done, ()) = tokio::join!(gives, server);
    assert_eq!(done, Done::Vouched);
    assert!(bench.shows(<[_]>::is_empty).await.is_empty());
    let again = bench.vouches.give(asked.request, Some(&number), 1).await;
    assert_eq!(again, Done::NotDone(Why::NotThere));
}

#[tokio::test]
async fn a_wrong_number_or_a_no_end_the_join_and_nothing_is_signed() {
    let mut bench = bench().await;
    let wrong = Done::NotDone(Why::WrongNumber);
    for (typed, why, end) in [
        (Some("wrong"), NotVouched::WrongNumber, wrong),
        (None, NotVouched::SaidNo, Done::GivenUp),
    ] {
        let (mut rings, _) = bench.rings(&new_one());
        let asked = bench.shows_one().await;
        let gives = bench.vouches.give(asked.request, typed, 1);
        let (done, said) = tokio::join!(gives, rings.answer());
        assert_eq!((done, said), (end, Err(why)));
        bench.shows(<[_]>::is_empty).await;
    }
}

#[tokio::test]
async fn after_ten_answers_even_if_no_nothing_shows_and_the_new_one_learns_why() {
    let mut bench = bench().await;
    for _ in 0..TRIES_A_DAY {
        let (mut rings, _) = bench.rings(&new_one());
        let asked = bench.shows(|it| it.len() == 1).await[0];
        let (done, _) = tokio::join!(bench.vouches.give(asked.request, None, 1), rings.answer());
        assert_eq!(done, Done::GivenUp);
        bench.shows(<[_]>::is_empty).await;
        bench.watched.send_replace(false);
        bench.watched.send_replace(true);
    }
    let (mut rings, _) = bench.rings(&new_one());
    let said = timeout(SOON, rings.answer()).await.unwrap();
    assert_eq!(said, Err(NotVouched::TooManyTries));
    assert!(bench.told.borrow().is_empty());
}

#[tokio::test]
async fn one_answered_elsewhere_is_told_apart_from_one_that_just_ended() {
    let mut bench = bench().await;
    let windows = MachineId::new([9; 32]);
    let proof = joined(&bench.server.keys.0, &new_one()).0;
    let may = BTreeSet::from([bench.mac.keys.identity(), windows]);
    let bell = bench.bell();
    let mut rings = bell.ring(&proof, may, NOW + 200).unwrap();
    let asked = bench.shows_one().await;
    let of = bell.seen_by(windows, NOW).open.unwrap().of;
    let no = Verdict::No(NotVouched::SaidNo);
    let (landed, _) = tokio::join!(bell.hear(windows, of, no, NOW), rings.answer());
    assert_eq!(landed, Landed::Taken);
    let marked = bench.shows(|it| it.iter().any(|it| it.answered)).await;
    assert_eq!(marked[0].request, asked.request);
    let late = bench.vouches.give(asked.request, None, 1).await;
    assert_eq!(late, Done::NotDone(Why::AnsweredElsewhere));
    let (second, _) = bench.rings(&new_one());
    let both = bench.shows(|it| it.len() == 2).await;
    assert_eq!([both[0].answered, both[1].answered], [true, false]);
    drop(second);
    let left = bench.shows(|it| it.len() == 1).await;
    assert_eq!(left[0].request, asked.request, "the other just ended");
}

#[tokio::test]
async fn what_another_server_was_asked_is_never_shown_nor_signed() {
    let bench = bench().await;
    let another = Computer::new(Role::Receives);
    let _rings = bench.rings_with(&joined(&another, &new_one()).0);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!bench.told.has_changed().unwrap());
}

#[tokio::test]
async fn hidden_nothing_is_asked_and_in_any_tab_it_is() {
    let mut bench = bench().await;
    bench.watched.send_replace(false);
    bench.in_sight.send_replace(false);
    tokio::time::sleep(Duration::from_millis(200)).await;
    let (_rings, _) = bench.rings(&new_one());
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert!(!bench.told.has_changed().unwrap());
    bench.in_sight.send_replace(true);
    bench.shows_one().await;
}

#[tokio::test]
async fn past_its_time_it_leaves_the_screen_even_with_the_server_gone() {
    let mut bench = bench().await;
    let (_rings, _) = bench.rings(&new_one());
    let asked = bench.shows_one().await;
    bench.server.endpoint.close().await;
    bench.clock.store(NOW + 200, Ordering::Relaxed);
    bench.in_sight.send_replace(false);
    bench.watched.send_replace(false);
    bench.shows(<[_]>::is_empty).await;
    let late = bench.vouches.give(asked.request, None, 1).await;
    assert_eq!(late, Done::NotDone(Why::NotThere));
}

#[tokio::test]
async fn the_list_names_who_leaves_a_server_with_this_one() {
    let bench = bench().await;
    let new = new_one();
    let proof = joined(&bench.server.keys.0, &new).0;
    let vouch = crate::roster::tests::vouch(&bench.mac.keys.0, &proof);
    {
        let mut list = bench.server.list.lock().unwrap();
        list.add("two", &proof, Some(vouch), NOW).unwrap();
    }
    bench.watched.send_replace(false);
    bench.watched.send_replace(true);
    let goes = BTreeSet::from([proof.machine()]);
    let named = timeout(SOON, async {
        while bench.mac.host.listed().await[0].vouched != goes {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    assert!(named.await.is_ok());
    let kept = GoesWith::at(&bench.mac.folder.0);
    assert_eq!(kept.of(bench.server.keys.identity()), goes);
}

fn said_of(proof: &Proof, of: [u8; 32]) -> Petitions {
    let open = Petition {
        of: Base64Bytes(of),
        proof: Box::new(KeptProof::keep(proof)),
        seconds_left: 200,
    };
    Petitions {
        open: Some(open),
        ..Petitions::default()
    }
}

#[tokio::test]
async fn a_request_that_does_not_hold_together_is_never_shown() {
    let bench = bench().await;
    let on = bench.server.keys.identity();
    let proof = joined(&bench.server.keys.0, &new_one()).0;
    let of = proof.transcript().unwrap();
    let mut unsigned = proof.clone();
    unsigned.signed_there[9] ^= 1;
    bench.server.endpoint.close().await;
    for wrong in [said_of(&unsigned, of), said_of(&proof, [7; 32])] {
        assert_eq!(bench.vouches.heard(on, &wrong), None);
        let first = bench.vouches.give(1, None, 1).await;
        assert_eq!(first, Done::NotDone(Why::NotThere));
    }
}

#[tokio::test]
async fn an_answer_that_was_on_its_way_does_not_bring_back_what_was_answered() {
    let mut bench = bench().await;
    let (mut rings, proof) = bench.rings(&new_one());
    let asked = bench.shows_one().await;
    let gives = bench.vouches.give(asked.request, None, 1);
    let (done, _) = tokio::join!(gives, rings.answer());
    assert_eq!(done, Done::GivenUp);
    let late = said_of(&proof, proof.transcript().unwrap());
    bench.vouches.heard(bench.server.keys.identity(), &late);
    let next = bench.vouches.give(asked.request + 1, None, 1).await;
    assert_eq!(next, Done::NotDone(Why::NotThere));
}

#[tokio::test]
async fn a_box_that_failed_or_was_closed_leaves_the_request_to_try_again() {
    let mut bench = bench().await;
    let (_rings, proof) = bench.rings(&new_one());
    let asked = bench.shows_one().await;
    let number = proof.shown_there();
    for (why, end) in [
        (NoYes::SaidNo, Why::NotAccepted),
        (NoYes::Failed, Why::Failed),
    ] {
        GIVES_NO_YES.set(Some(why));
        let done = bench.vouches.give(asked.request, Some(&number), 1).await;
        assert_eq!(done, Done::NotDone(end));
    }
    let by = bench.mac.keys.identity();
    assert!(bench.bell().seen_by(by, NOW).open.is_some());
}
