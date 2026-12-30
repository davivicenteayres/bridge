use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::*;
use crate::join::Asks;
use crate::join::tests::{Computer, NOW, SESSION, point};
use crate::peers::OrderKey;
use crate::roster::CouldNotAsk;
use crate::roster::tests::Folder;

struct Safe {
    computer: Computer,
    made: RefCell<BTreeMap<String, EcdsaKeyPair>>,
}

impl Safe {
    fn new(role: Role) -> Rc<Self> {
        Rc::new(Self {
            computer: Computer::new(role),
            made: RefCell::default(),
        })
    }
}

impl Keys for Rc<Safe> {
    fn asks(&self) -> Asks {
        match self.computer.role {
            Role::Controls => Asks::APerson,
            Role::Receives => Asks::TheTerminal,
        }
    }

    fn identity(&self) -> MachineId {
        self.computer.card().identity
    }

    fn orders(&self) -> Result<Option<OrderKey>, CouldNotAsk> {
        Ok(self.computer.card().orders)
    }

    fn confirms(&self, bridge: &str) -> Result<Option<ConfirmKey>, CouldNotAsk> {
        let made = self.made.borrow();
        Ok(made.get(bridge).map(|key| ConfirmKey::Enclave(point(key))))
    }

    fn sign_list(&self, text: &str) -> Option<Vec<u8>> {
        let text = text.as_bytes();
        Some(match self.computer.role {
            Role::Controls => {
                let signed = self.computer.orders.sign(&SystemRandom::new(), text);
                signed.ok()?.as_ref().to_vec()
            }
            Role::Receives => self.computer.identity.sign(text).as_ref().to_vec(),
        })
    }
}

impl JoinKeys for Rc<Safe> {
    async fn make_confirm(&self, name: &str) -> Option<Option<ConfirmKey>> {
        if self.computer.role == Role::Receives {
            return Some(None);
        }
        let key = EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING).ok()?;
        self.made.borrow_mut().insert(name.to_owned(), key);
        self.confirms(name).ok()
    }

    async fn accept(&self, name: &str, joining: &Accepting) -> Option<Vec<u8>> {
        let text = joining.to_sign();
        let made = self.made.borrow();
        Some(match made.get(name) {
            Some(key) => {
                let signed = key.sign(&SystemRandom::new(), text.as_bytes());
                signed.ok()?.as_ref().to_vec()
            }
            None => self
                .computer
                .identity
                .sign(text.as_bytes())
                .as_ref()
                .to_vec(),
        })
    }

    fn delete_confirm(&self, name: &str) -> bool {
        self.made.borrow_mut().remove(name);
        true
    }
}

struct Line {
    to: UnboundedSender<Vec<u8>>,
    from: UnboundedReceiver<Vec<u8>>,
}

impl Wire for Line {
    async fn send(&mut self, message: Vec<u8>) -> Option<()> {
        drop(self.to.send(message));
        Some(())
    }

    async fn receive(&mut self) -> Option<Vec<u8>> {
        self.from.recv().await
    }
}

#[derive(Clone, Copy, Debug)]
enum Meddling {
    Nothing,
    Cuts,
    Changes,
    Repeats,
    Reflects,
    Holds,
}

async fn middle(
    mut from: [UnboundedReceiver<Vec<u8>>; 2],
    to: [UnboundedSender<Vec<u8>>; 2],
    (does, side, at): (Meddling, usize, usize),
) {
    let mut seen = [0, 0];
    loop {
        let [from_a, from_b] = &mut from;
        let (who, message) = tokio::select! {
            Some(message) = from_a.recv() => (0, message),
            Some(message) = from_b.recv() => (1, message),
            else => return,
        };
        let is_the_one = who == side && seen[who] == at;
        seen[who] += 1;
        let (there, back) = (&to[1 - who], &to[who]);
        if !is_the_one {
            drop(there.send(message));
            continue;
        }
        match does {
            Meddling::Nothing => drop(there.send(message)),
            Meddling::Cuts => return,
            Meddling::Changes => {
                let mut changed = message;
                let middle = changed.len() / 2;
                changed[middle] = if changed[middle] == b'A' { b'B' } else { b'A' };
                drop(there.send(changed));
            }
            Meddling::Repeats => {
                drop(there.send(message.clone()));
                drop(there.send(message));
            }
            Meddling::Reflects => drop(back.send(message)),
            Meddling::Holds => {}
        }
    }
}

struct Reader {
    shows: Rc<RefCell<[Option<String>; 2]>>,
    side: usize,
    refuses: bool,
}

impl Person for Reader {
    async fn type_the_other_number(&self, shown_here: &str) -> Option<String> {
        self.shows.borrow_mut()[self.side] = Some(shown_here.to_owned());
        loop {
            if self.refuses {
                return None;
            }
            if let Some(number) = self.shows.borrow()[1 - self.side].clone() {
                return Some(number);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    async fn vouch_for(&self, _proof: &Proof) -> Option<Vouch> {
        None
    }
}

struct Ends {
    folders: [Folder; 2],
    safes: [Rc<Safe>; 2],
    results: [Result<MachineId, JoinError>; 2],
}

async fn run(roles: [Role; 2], meddles: (Meddling, usize, usize), refuses: [bool; 2]) -> Ends {
    let (folders, safes) = ([Folder::new(), Folder::new()], roles.map(Safe::new));
    let mut rosters =
        [0, 1].map(|at| Roster::open(&folders[at].0, roles[at], Rc::clone(&safes[at])).unwrap());
    let [(a_out, a_mid), (b_out, b_mid)] = [unbounded_channel(), unbounded_channel()];
    let [(mid_a, a_in), (mid_b, b_in)] = [unbounded_channel(), unbounded_channel()];
    let mut lines = [
        Line {
            to: a_out,
            from: a_in,
        },
        Line {
            to: b_out,
            from: b_in,
        },
    ];
    let shows = Rc::new(RefCell::new([None, None]));
    let started = tokio::time::Instant::now();
    let now = move || NOW + started.elapsed().as_secs();
    let people = [0, 1].map(|side| Reader {
        shows: Rc::clone(&shows),
        side,
        refuses: refuses[side],
    });
    let [roster_a, roster_b] = &mut rosters;
    let [line_a, line_b] = &mut lines;
    let meeting = |side, person| Meeting {
        session: SESSION,
        side,
        person,
        now: &now,
    };
    let (at_a, at_b) = (meeting(Side::A, &people[0]), meeting(Side::B, &people[1]));
    let both = async { tokio::join!(join(roster_a, line_a, &at_a), join(roster_b, line_b, &at_b)) };
    let middle = middle([a_mid, b_mid], [mid_a, mid_b], meddles);
    let (results, ()) = tokio::select! {
        results = both => (results, ()),
        () = async { middle.await; std::future::pending::<()>().await } => unreachable!(),
    };
    Ends {
        folders,
        safes,
        results: results.into(),
    }
}

fn waiting(ends: &Ends, at: usize) -> Vec<MachineId> {
    let role = ends.safes[at].computer.role;
    let roster = Roster::open(&ends.folders[at].0, role, Rc::clone(&ends.safes[at])).unwrap();
    assert_eq!(roster.peers().machines().count(), 0, "nobody has met yet");
    roster.waiting(NOW).collect()
}

fn after_five_minutes(ends: &Ends, at: usize) {
    let role = ends.safes[at].computer.role;
    let mut roster = Roster::open(&ends.folders[at].0, role, Rc::clone(&ends.safes[at])).unwrap();
    roster.drop_the_late(NOW + 2 * LASTS_SECONDS).unwrap();
    delete_left_keys(&roster).unwrap();
    assert_eq!(roster.bridge_names().count(), 0);
    assert_eq!(roster.keys_to_delete(), Ok(Vec::new()));
    assert!(ends.safes[at].made.borrow().is_empty(), "no key is left");
}

#[tokio::test(start_paused = true)]
async fn two_computers_end_with_the_same_bridge_waiting_for_the_tunnel() {
    for roles in [
        [Role::Controls, Role::Controls],
        [Role::Controls, Role::Receives],
        [Role::Receives, Role::Controls],
    ] {
        let ends = run(roles, (Meddling::Nothing, 0, 0), [false, false]).await;
        for at in [0, 1] {
            let other = ends.safes[1 - at].identity();
            assert_eq!(ends.results[at], Ok(other));
            assert_eq!(waiting(&ends, at), [other]);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn whatever_the_middle_does_nobody_joins_the_wrong_one_and_no_key_is_left() {
    for does in [
        Meddling::Cuts,
        Meddling::Changes,
        Meddling::Repeats,
        Meddling::Reflects,
        Meddling::Holds,
    ] {
        for (side, at) in [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2)] {
            let roles = [Role::Controls, Role::Controls];
            let ends = run(roles, (does, side, at), [false, false]).await;
            let joined = ends.results.iter().filter(|end| end.is_ok()).count();
            let last_repeated = matches!(does, Meddling::Repeats) && at == 2;
            assert_eq!(joined == 2, last_repeated, "{does:?} {side} {at}");
            for here in [0, 1] {
                let other = ends.safes[1 - here].identity();
                match ends.results[here] {
                    Ok(machine) => assert_eq!(machine, other),
                    Err(_) => {
                        assert!(waiting(&ends, here).is_empty(), "{does:?} {side} {at}");
                        assert!(ends.safes[here].made.borrow().is_empty());
                    }
                }
                after_five_minutes(&ends, here);
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_person_who_says_no_ends_it_on_both_sides() {
    let roles = [Role::Controls, Role::Controls];
    let ends = run(roles, (Meddling::Nothing, 0, 0), [true, false]).await;
    assert_eq!(ends.results[0], Err(JoinError::NotAccepted));
    assert_eq!(ends.results[1], Err(JoinError::Exchange(Failure::Expired)));
    for at in [0, 1] {
        assert!(waiting(&ends, at).is_empty());
        assert!(ends.safes[at].made.borrow().is_empty());
    }
}

#[tokio::test(start_paused = true)]
async fn the_eleventh_try_of_the_day_makes_no_key_and_shows_no_number() {
    struct Nobody(Cell<bool>);
    impl Person for Nobody {
        async fn type_the_other_number(&self, _: &str) -> Option<String> {
            self.0.set(true);
            None
        }
        async fn vouch_for(&self, _: &Proof) -> Option<Vouch> {
            None
        }
    }
    let (folder, safe) = (Folder::new(), Safe::new(Role::Controls));
    let mut roster = Roster::open(&folder.0, Role::Controls, Rc::clone(&safe)).unwrap();
    for _ in 0..crate::roster::TRIES_A_DAY {
        roster.count_a_try(NOW).unwrap();
    }
    let ((to, _kept), (_other, from)) = (unbounded_channel(), unbounded_channel());
    let person = Nobody(Cell::new(false));
    let meeting = Meeting {
        session: SESSION,
        side: Side::A,
        person: &person,
        now: &|| NOW,
    };
    let refused = join(&mut roster, &mut Line { to, from }, &meeting).await;
    assert_eq!(refused, Err(JoinError::List(RosterError::TooManyTries)));
    assert!(!person.0.get() && safe.made.borrow().is_empty());
}
