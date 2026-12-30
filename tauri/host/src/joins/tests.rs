use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use serde_json::json;
use tokio::time::sleep;

use super::*;
use crate::confirm::Role;
use crate::join::tests::NOW;
use crate::joining::tests::server::{Loses, NAME, Scene, scene};
use crate::joining::tests::{Safe, list_of};
use crate::roster::Keys;
use crate::roster::tests::Folder;

type Table = Joins<Loses, Rc<Mutex<Roster<Rc<Safe>>>>>;

const SOON: Duration = Duration::from_secs(5);

struct Seat {
    table: Table,
    expected: Arc<Mutex<Vec<MachineId>>>,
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
    let list = Rc::new(list_of(folder, &scene.safes[at]));
    let server = Server::new(scene.line(None), NAME.to_owned(), ours, signs).hurried();
    Seat {
        table: Joins {
            server,
            list,
            expects: Box::new(move |machine| expecting.lock().unwrap().push(machine)),
            now: || NOW,
            one: Turn::new(()),
        },
        expected,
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
    _folders: [Folder; 2],
}

async fn two(roles: [Role; 2]) -> Two {
    let scene = scene(roles).await;
    let folders = [Folder::new(), Folder::new()];
    let seats = [0, 1].map(|at| seat(&scene, at, &folders[at]));
    Two {
        scene,
        seats,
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

#[tokio::test]
async fn a_computer_already_in_the_list_shows_no_number() {
    let two = two(BOTH).await;
    let [a, b] = &two.seats;
    let people = async {
        let (at_a, at_b) = tokio::join!(a.number(), b.number());
        a.types(at_b);
        b.types(at_a);
    };
    tokio::join!(a.joins(), b.joins(), people);
    a.news.borrow_mut().clear();
    let fresh = Folder::new();
    let again = seat(&two.scene, 1, &fresh);
    let (at_a, at_b) = tokio::join!(a.joins(), again.joins());
    assert_eq!(at_a, Done::NotDone(Why::AlreadyThere));
    assert_eq!(at_b, Done::NotDone(Why::OtherStopped));
    assert_eq!(*a.news.borrow(), [News::WaitsForOther]);
}

#[tokio::test]
async fn one_with_a_bridge_that_needs_a_yes_from_it_does_not_even_begin() {
    let two = two(BOTH).await;
    let [a, b] = &two.seats;
    let people = async {
        let (at_a, at_b) = tokio::join!(a.number(), b.number());
        a.types(at_b);
        b.types(at_a);
    };
    tokio::join!(a.joins(), b.joins(), people);
    b.news.borrow_mut().clear();
    assert_eq!(b.joins().await, Done::NotDone(Why::NeedsAVouch));
    assert!(b.news.borrow().is_empty());
}
