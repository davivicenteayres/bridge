use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde_json::json;
use tokio::time::sleep;

use super::*;
use crate::confirm::Role;
use crate::join::tests::{Computer, NOW, joined};
use crate::joining::tests::server::{Loses, NAME, Scene, scene};
use crate::joining::tests::{Safe, list_of};
use crate::roster::Keys;
use crate::roster::tests::{Folder, vouch};
use crate::vouching::{Landed, Petitions, Signature, Verdict};

type Table = Joins<Loses, Rc<Mutex<Roster<Rc<Safe>>>>>;

const SOON: Duration = Duration::from_secs(5);

struct Seat {
    table: Table,
    expected: Arc<Mutex<Vec<MachineId>>>,
    moving: Arc<AtomicBool>,
    news: Rc<RefCell<Vec<News>>>,
    types: RefCell<Option<oneshot::Sender<String>>>,
    closes: Cell<bool>,
}

fn seat(scene: &Scene, at: usize, folder: &Folder) -> Seat {
    let secret = scene.safes[at].secret_for_tests();
    let signs: Signs = Box::new(move |text| secret.sign(text.as_bytes()).to_bytes().to_vec());
    let ours = scene.safes[at].identity();
    let expected = Arc::new(Mutex::new(Vec::new()));
    let expecting = Arc::clone(&expected);
    let moving = Arc::new(AtomicBool::new(false));
    let list = Rc::new(list_of(folder, &scene.safes[at]));
    let server = Server::new(scene.line(None), NAME.to_owned(), ours, signs).hurried();
    Seat {
        table: Joins {
            server,
            list,
            expects: Box::new(move |machine| expecting.lock().unwrap().push(machine)),
            inside: None,
            is_moving: Box::new({
                let moving = Arc::clone(&moving);
                move |_| moving.load(Ordering::Relaxed)
            }),
            now: || NOW,
            one: Turn::new(()),
            bell: Default::default(),
        },
        expected,
        moving,
        news: Rc::default(),
        types: RefCell::default(),
        closes: Cell::new(false),
    }
}

impl Seat {
    async fn joins(&self) -> Done {
        let (types, typed) = oneshot::channel();
        *self.types.borrow_mut() = Some(types);
        let asked = Asked {
            errand: 7,
            news: |it| self.news.borrow_mut().push(it),
            typed: Some(typed),
        };
        let joins = self.table.join(asked, || self.closes.get());
        tokio::time::timeout(SOON, joins).await.unwrap()
    }

    async fn sees(&self, what: impl Fn(&News) -> bool) {
        while !self.news.borrow().iter().any(&what) {
            sleep(Duration::from_millis(5)).await;
        }
    }

    async fn number(&self) -> String {
        self.sees(|it| matches!(it, News::Met { .. })).await;
        let news = self.news.borrow();
        let number = news.iter().find_map(|it| match it {
            News::Met { number, .. } => Some(number.clone()),
            _ => None,
        });
        number.unwrap()
    }

    fn types(&self, number: String) {
        let types = self.types.borrow_mut().take().unwrap();
        types.send(number).unwrap();
    }
}

struct Two {
    scene: Scene,
    seats: [Seat; 2],
    spare: [Folder; 2],
    _folders: [Folder; 2],
}

impl Two {
    fn transcript(&self, at: usize) -> Option<[u8; 32]> {
        let other = self.scene.safes[1 - at].identity();
        self.seats[at]
            .table
            .list
            .lock()
            .unwrap()
            .transcript_of(other)
    }
}

async fn two(roles: [Role; 2]) -> Two {
    let scene = scene(roles).await;
    let folders = [Folder::new(), Folder::new()];
    let seats = [0, 1].map(|at| seat(&scene, at, &folders[at]));
    Two {
        scene,
        seats,
        spare: [Folder::new(), Folder::new()],
        _folders: folders,
    }
}

const BOTH: [Role; 2] = [Role::Controls, Role::Receives];

fn wrong(number: &str) -> String {
    let last = if number.ends_with('0') { '1' } else { '0' };
    format!("{}{last}", &number[..5])
}

#[tokio::test]
async fn each_types_the_number_of_the_other_and_never_sees_it_here() {
    let two = two(BOTH).await;
    let [a, b] = &two.seats;
    let people = async {
        let (at_a, at_b) = tokio::join!(a.number(), b.number());
        assert_ne!(at_a, at_b);
        for (seat, theirs) in [(a, &at_b), (b, &at_a)] {
            let said = json!(*seat.news.borrow()).to_string();
            assert!(!said.contains(theirs.as_str()), "it says the other number");
            seat.types(theirs.clone());
        }
    };
    let (joined_a, joined_b, ()) = tokio::join!(a.joins(), b.joins(), people);
    for (at, seat, joined) in [(0, a, joined_a), (1, b, joined_b)] {
        let machine = two.scene.safes[1 - at].identity();
        assert_eq!(joined, Done::Joined { machine });
        assert_eq!(*seat.expected.lock().unwrap(), [machine]);
        let news = seat.news.borrow();
        assert!(matches!(
            news.as_slice(),
            [
                News::WaitsForOther,
                News::Met {
                    seconds_left: 299..=300,
                    ..
                },
                News::WaitsForTheirYes
            ]
        ));
    }
}

#[tokio::test]
async fn a_wrong_number_ends_it_on_both_sides_at_once() {
    let two = two(BOTH).await;
    let [a, b] = &two.seats;
    let person = async {
        let (_, at_b) = tokio::join!(a.number(), b.number());
        a.types(wrong(&at_b));
    };
    let (at_a, at_b, ()) = tokio::join!(a.joins(), b.joins(), person);
    assert_eq!(at_a, Done::NotDone(Why::WrongNumber));
    assert_eq!(at_b, Done::NotDone(Why::OtherStopped), "nobody typed there");
    assert!(b.expected.lock().unwrap().is_empty());
}

#[tokio::test]
async fn closing_the_screen_ends_it_on_the_other_side_and_leaves_the_way_free() {
    let two = two(BOTH).await;
    let [a, b] = &two.seats;
    let alone = async {
        a.sees(|it| *it == News::WaitsForOther).await;
        a.closes.set(true);
    };
    assert_eq!(tokio::join!(a.joins(), alone).0, Done::GivenUp);
    a.closes.set(false);
    a.news.borrow_mut().clear();
    let person = async {
        let _both = tokio::join!(a.number(), b.number());
        a.closes.set(true);
    };
    let (at_a, at_b, ()) = tokio::join!(a.joins(), b.joins(), person);
    assert_eq!(
        (at_a, at_b),
        (Done::GivenUp, Done::NotDone(Why::OtherStopped))
    );
}

#[tokio::test]
async fn one_that_accepted_and_never_heard_back_says_it_may_be_half_done() {
    let two = two(BOTH).await;
    let [a, b] = &two.seats;
    let person = async {
        let (_, at_b) = tokio::join!(a.number(), b.number());
        a.types(at_b);
        a.sees(|it| *it == News::WaitsForTheirYes).await;
        b.closes.set(true);
    };
    let (at_a, at_b, ()) = tokio::join!(a.joins(), b.joins(), person);
    assert_eq!(
        (at_a, at_b),
        (Done::NotDone(Why::Incomplete), Done::GivenUp)
    );
}

async fn both_join(two: &Two) {
    let [a, b] = &two.seats;
    let people = async {
        let (at_a, at_b) = tokio::join!(a.number(), b.number());
        a.types(at_b);
        b.types(at_a);
    };
    let (at_a, at_b, ()) = tokio::join!(a.joins(), b.joins(), people);
    for end in [&at_a, &at_b] {
        assert!(matches!(end, Done::Joined { .. }), "{end:?}");
    }
    for (at, seat) in [(0, a), (1, b)] {
        let other = two.scene.safes[1 - at].identity();
        let mut list = seat.table.list.lock().unwrap();
        let said = list.transcript_of(other).unwrap();
        list.met(other, &said, NOW).unwrap();
        seat.news.borrow_mut().clear();
    }
}

#[tokio::test]
async fn joining_again_changes_the_bridge_of_both_even_when_one_had_none() {
    let mut two = two(BOTH).await;
    both_join(&two).await;
    let old = [0, 1].map(|at| two.transcript(at).unwrap());
    both_join(&two).await;
    let new = [0, 1].map(|at| two.transcript(at).unwrap());
    assert!(old[0] == old[1] && new[0] == new[1] && old[0] != new[0]);
    for lost in [0, 1] {
        two.seats[lost] = seat(&two.scene, lost, &two.spare[lost]);
        assert_eq!(two.transcript(lost), None);
        both_join(&two).await;
        assert_eq!(two.transcript(0), two.transcript(1));
    }
}

#[tokio::test]
async fn a_move_halfway_keeps_the_old_bridge() {
    let two = two(BOTH).await;
    both_join(&two).await;
    let old = two.transcript(0);
    let [a, b] = &two.seats;
    a.moving.store(true, Ordering::Relaxed);
    let (at_a, at_b) = tokio::join!(a.joins(), b.joins());
    assert_eq!(at_a, Done::NotDone(Why::Moving));
    assert_eq!(at_b, Done::NotDone(Why::OtherStopped));
    assert_eq!(*a.news.borrow(), [News::WaitsForOther]);
    assert!(two.transcript(0) == old && two.transcript(1) == old);
}

#[tokio::test]
async fn one_that_was_forgotten_is_refused_by_name_and_shows_no_number() {
    let two = two(BOTH).await;
    both_join(&two).await;
    let a = &two.seats[0];
    let gone = two.scene.safes[1].identity();
    a.table.list.lock().unwrap().forget(gone).unwrap();
    let fresh = Folder::new();
    let again = seat(&two.scene, 1, &fresh);
    let (at_a, at_b) = tokio::join!(a.joins(), again.joins());
    assert_eq!(at_a, Done::NotDone(Why::ForgottenHere));
    assert_eq!(at_b, Done::NotDone(Why::OtherStopped));
}

fn is_waiting_for(seat: &Seat, here: &Computer, there: &Computer) -> Proof {
    let (proof, _) = joined(here, there);
    let mut list = seat.table.list.lock().unwrap();
    list.add(&"ab".repeat(16), &proof, None, NOW).unwrap();
    proof
}

fn has_met(seat: &Seat, here: &Computer, there: &Computer) {
    let proof = is_waiting_for(seat, here, there);
    let mut list = seat.table.list.lock().unwrap();
    let said = proof.transcript().unwrap();
    list.met(proof.machine(), &said, NOW).unwrap();
}

#[tokio::test]
async fn with_nobody_to_say_yes_yet_it_is_refused_before_any_number() {
    let two = two(BOTH).await;
    let [a, b] = &two.seats;
    let first = Computer::new(Role::Controls);
    is_waiting_for(b, &two.scene.safes[1].computer, &first);
    let (at_a, at_b) = tokio::join!(a.joins(), b.joins());
    assert_eq!(at_b, Done::NotDone(Why::NeedsAVouch));
    assert_eq!(at_a, Done::NotDone(Why::OtherStopped));
    assert_eq!(*b.news.borrow(), [News::WaitsForOther]);
}

#[tokio::test]
async fn once_it_is_kept_giving_up_does_not_say_that_nothing_was_done() {
    let two = two(BOTH).await;
    let [a, b] = &two.seats;
    let first = Computer::new(Role::Controls);
    let by = first.card().identity;
    has_met(b, &two.scene.safes[1].computer, &first);
    let bell = &b.table.bell;
    let person = async {
        let (at_a, at_b) = tokio::join!(a.number(), b.number());
        a.types(at_b);
        b.types(at_a);
        a.sees(|it| matches!(it, News::WaitsForAVouch { .. })).await;
        let petition = bell.seen_by(by, NOW).open.unwrap();
        let proof = petition.proof.read().unwrap();
        b.table.server.line().is_down.set(true);
        let yes = Verdict::Yes(Signature(vouch(&first, &proof).signature));
        assert_eq!(bell.hear(by, petition.of, yes, NOW).await, Landed::Taken);
        assert!(two.transcript(1).is_some());
        b.closes.set(true);
        a.closes.set(true);
    };
    let (_, at_b, ()) = tokio::join!(a.joins(), b.joins(), person);
    assert_eq!(at_b, Done::NotDone(Why::Incomplete));
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Vouches,
    VouchesForAnother,
    VouchesForAnotherServer,
    IsForgottenMeanwhile,
    SaysNo,
    Nothing,
}

#[tokio::test]
async fn another_controller_enters_only_with_the_yes_of_the_first() {
    for does in [
        Does::Vouches,
        Does::VouchesForAnother,
        Does::VouchesForAnotherServer,
        Does::IsForgottenMeanwhile,
        Does::SaysNo,
        Does::Nothing,
    ] {
        let two = two(BOTH).await;
        let [a, b] = &two.seats;
        let first = Computer::new(Role::Controls);
        let by = first.card().identity;
        has_met(b, &two.scene.safes[1].computer, &first);
        let bell = &b.table.bell;
        let person = async {
            let (at_a, at_b) = tokio::join!(a.number(), b.number());
            assert_eq!(bell.seen_by(by, NOW), Petitions::default());
            a.types(at_b);
            b.types(at_a);
            a.sees(|it| matches!(it, News::WaitsForAVouch { .. })).await;
            assert_eq!(two.transcript(0), None, "nothing is kept yet");
            let petition = bell.seen_by(by, NOW).open.unwrap();
            let proof = petition.proof.read().unwrap();
            let says = |proof: &Proof| Verdict::Yes(Signature(vouch(&first, proof).signature));
            let (landed, said) = match does {
                Does::Vouches => (Landed::Taken, says(&proof)),
                Does::SaysNo => (Landed::Taken, Verdict::No(NotVouched::SaidNo)),
                Does::VouchesForAnother => {
                    let here = &two.scene.safes[1].computer;
                    let another = joined(here, &Computer::new(Role::Controls)).0;
                    (Landed::Refused, says(&another))
                }
                Does::VouchesForAnotherServer => {
                    let new = &two.scene.safes[0].computer;
                    let another = joined(&Computer::new(Role::Receives), new).0;
                    (Landed::Refused, says(&another))
                }
                Does::IsForgottenMeanwhile => {
                    b.table.list.lock().unwrap().forget(by).unwrap();
                    (Landed::Refused, says(&proof))
                }
                Does::Nothing => {
                    a.closes.set(true);
                    return;
                }
            };
            assert_eq!(bell.hear(by, petition.of, said, NOW).await, landed);
            if landed == Landed::Refused {
                assert_eq!(two.transcript(0), None, "{does:?}");
                a.closes.set(true);
            }
        };
        let (at_a, at_b, ()) = tokio::join!(a.joins(), b.joins(), person);
        let ids = [0, 1].map(|at: usize| two.scene.safes[at].identity());
        let ends = match does {
            Does::Vouches => [ids[1], ids[0]].map(|machine| Done::Joined { machine }),
            Does::SaysNo => [(); 2].map(|()| Done::NotDone(Why::NotVouched)),
            _ => [Done::GivenUp, Done::NotDone(Why::OtherStopped)],
        };
        assert_eq!([at_a, at_b], ends, "{does:?}");
        let is_in = does == Does::Vouches;
        for at in [0, 1] {
            assert_eq!(two.transcript(at).is_some(), is_in, "{does:?} {at}");
        }
        assert_eq!(bell.seen_by(by, NOW).open, None, "{does:?}");
        let news = a.news.borrow();
        let waits = news.iter().find_map(|it| match it {
            News::WaitsForAVouch { by, .. } => Some(by.clone()),
            _ => None,
        });
        assert_eq!(waits, Some(vec![by]));
    }
}

#[tokio::test]
async fn with_the_server_down_from_the_start_it_says_so_and_waits_for_nobody() {
    let two = two(BOTH).await;
    let a = &two.seats[0];
    a.table.server.line().is_down.set(true);
    assert_eq!(a.joins().await, Done::NotDone(Why::NoAnswer));
    assert!(a.news.borrow().is_empty());
    let heard = a.table.server.line().heard.borrow().len();
    assert_eq!(heard, 4, "three tries and one to give up");
}

#[tokio::test]
async fn a_server_that_goes_down_while_it_waits_and_comes_back_is_waited_for() {
    let two = two(BOTH).await;
    let [a, b] = &two.seats;
    let line = a.table.server.line();
    let person = async {
        a.sees(|it| *it == News::WaitsForOther).await;
        line.is_down.set(true);
        let before = line.heard.borrow().len();
        while line.heard.borrow().len() < before + 6 {
            sleep(Duration::from_millis(5)).await;
        }
        line.is_down.set(false);
        let people = async {
            let (at_a, at_b) = tokio::join!(a.number(), b.number());
            a.types(at_b);
            b.types(at_a);
        };
        tokio::join!(b.joins(), people).0
    };
    let (at_a, at_b) = tokio::join!(a.joins(), person);
    for end in [at_a, at_b] {
        assert!(matches!(end, Done::Joined { .. }), "{end:?}");
    }
}
