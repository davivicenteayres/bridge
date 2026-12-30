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

pub(crate) mod server;

pub(crate) struct Safe {
    pub(crate) computer: Computer,
    made: RefCell<BTreeMap<String, EcdsaKeyPair>>,
    accepted: Cell<usize>,
    lost_orders: Cell<bool>,
    cannot_keep: Cell<bool>,
    gives_no_yes: Cell<Option<NoYes>>,
}

impl Safe {
    pub(crate) fn new(role: Role) -> Rc<Self> {
        Rc::new(Self {
            computer: Computer::new(role),
            made: RefCell::default(),
            accepted: Cell::new(0),
            lost_orders: Cell::new(false),
            cannot_keep: Cell::new(false),
            gives_no_yes: Cell::new(None),
        })
    }
}

impl Safe {
    #[cfg(target_os = "macos")]
    pub(crate) fn keys_for_the_mac(&self) -> serde_json::Value {
        use aws_lc_rs::signature::KeyPair as _;

        let orders = self.computer.orders.to_pkcs8v1().unwrap();
        let made = self.made.borrow();
        let confirms = made.iter().map(|(name, key)| {
            let point = key.public_key().as_ref().to_vec();
            (name.clone(), serde_json::Value::from(point))
        });
        serde_json::json!({
            "machine": self.computer.card().identity.to_string(),
            "orders": orders.as_ref(),
            "confirms": confirms.collect::<serde_json::Map<_, _>>(),
        })
    }

    pub(crate) fn secret_for_tests(&self) -> iroh::SecretKey {
        iroh::SecretKey::from_bytes(&self.computer.seed)
    }

    pub(crate) fn sign_as_identity(&self, text: &str) -> Vec<u8> {
        self.computer
            .identity
            .sign(text.as_bytes())
            .as_ref()
            .to_vec()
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
        let orders = self.computer.card().orders;
        Ok(orders.filter(|_| !self.lost_orders.get()))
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

    async fn accept(&self, name: &str, joining: &Accepting) -> Result<Vec<u8>, NoYes> {
        self.accepted.set(self.accepted.get() + 1);
        if let Some(why) = self.gives_no_yes.get() {
            return Err(why);
        }
        let text = joining.to_sign();
        let made = self.made.borrow();
        Ok(match made.get(name) {
            Some(key) => {
                let signed = key.sign(&SystemRandom::new(), text.as_bytes());
                signed.unwrap().as_ref().to_vec()
            }
            None => self
                .computer
                .identity
                .sign(text.as_bytes())
                .as_ref()
                .to_vec(),
        })
    }

    async fn keep_confirm(&self, _name: &str) -> bool {
        !self.cannot_keep.get()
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

    async fn vouched(&self) -> Result<Vouch, NotVouched> {
        Err(NotVouched::SaidNo)
    }
}

struct Ends {
    folders: [Folder; 2],
    safes: [Rc<Safe>; 2],
    results: [Result<MachineId, JoinError>; 2],
}

async fn run(roles: [Role; 2], meddles: (Meddling, usize, usize), refuses: [bool; 2]) -> Ends {
    let (folders, safes) = ([Folder::new(), Folder::new()], roles.map(Safe::new));
    let rosters = [0, 1].map(|at| list_of(&folders[at], &safes[at]));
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
    let [roster_a, roster_b] = &rosters;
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
    delete_left_keys(&mut roster).unwrap();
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
        async fn vouched(&self) -> Result<Vouch, NotVouched> {
            Err(NotVouched::SaidNo)
        }
    }
    let (folder, safe) = (Folder::new(), Safe::new(Role::Controls));
    let roster = list_of(&folder, &safe);
    for _ in 0..crate::roster::TRIES_A_DAY {
        held(&roster).count_a_try(NOW).unwrap();
    }
    let ((to, _kept), (_other, from)) = (unbounded_channel(), unbounded_channel());
    let person = Nobody(Cell::new(false));
    let meeting = Meeting {
        session: SESSION,
        side: Side::A,
        person: &person,
        now: &|| NOW,
    };
    let refused = join(&roster, &mut Line { to, from }, &meeting).await;
    assert_eq!(refused, Err(JoinError::List(RosterError::TooManyTries)));
    assert!(!person.0.get() && safe.made.borrow().is_empty());
}

pub(crate) fn list_of(folder: &Folder, safe: &Rc<Safe>) -> Mutex<Roster<Rc<Safe>>> {
    let role = safe.computer.role;
    Mutex::new(Roster::open(&folder.0, role, Rc::clone(safe)).unwrap())
}

fn pair_of_lines() -> (Line, Line) {
    let ((to_b, from_a), (to_a, from_b)) = (unbounded_channel(), unbounded_channel());
    (
        Line {
            to: to_b,
            from: from_b,
        },
        Line {
            to: to_a,
            from: from_a,
        },
    )
}

type Screen = Rc<RefCell<Option<String>>>;

struct Eyes {
    mine: Screen,
    reads: Screen,
    vouches: Option<(Rc<Safe>, Duration)>,
    asked: RefCell<Option<(Proof, BTreeSet<MachineId>)>>,
    waits: RefCell<Option<BTreeSet<MachineId>>>,
}

impl Eyes {
    fn new(mine: &Screen, reads: &Screen) -> Self {
        Self {
            mine: Rc::clone(mine),
            reads: Rc::clone(reads),
            vouches: None,
            asked: RefCell::default(),
            waits: RefCell::default(),
        }
    }
}

impl Person for Eyes {
    async fn type_the_other_number(&self, shown_here: &str) -> Option<String> {
        *self.mine.borrow_mut() = Some(shown_here.to_owned());
        loop {
            if let Some(number) = self.reads.borrow().clone() {
                return Some(number);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    fn asks_for_a_vouch(&self, proof: &Proof, by: &BTreeSet<MachineId>, _until: u64) {
        *self.asked.borrow_mut() = Some((proof.clone(), by.clone()));
    }

    async fn vouched(&self) -> Result<Vouch, NotVouched> {
        let (by, after) = self.vouches.as_ref().ok_or(NotVouched::SaidNo)?;
        tokio::time::sleep(*after).await;
        let card = by.computer.card();
        let typed = self.reads.borrow().clone().unwrap();
        let (proof, _) = self.asked.borrow().clone().unwrap();
        let text = proof.vouch_text(card.identity, &proof.ours.card, &typed);
        let made = by.made.borrow();
        let key = made.values().next().unwrap();
        let signed = key.sign(&SystemRandom::new(), text.unwrap().as_bytes());
        Ok(Vouch {
            by: card.identity,
            signature: signed.unwrap().as_ref().to_vec(),
        })
    }

    fn waits_for_a_vouch(&self, by: BTreeSet<MachineId>) {
        *self.waits.borrow_mut() = Some(by);
    }
}

#[tokio::test(start_paused = true)]
async fn a_thief_that_joins_each_side_whole_with_its_own_keys_gets_no_signature() {
    let folders = [(); 4].map(|()| Folder::new());
    let safes = [(); 4].map(|()| Safe::new(Role::Controls));
    let lists = [0, 1, 2, 3].map(|at| list_of(&folders[at], &safes[at]));
    let screens: [Screen; 4] = Default::default();
    let ((mut mac, mut to_mac), (mut windows, mut to_windows)) = (pair_of_lines(), pair_of_lines());
    let people = [
        Eyes::new(&screens[0], &screens[1]),
        Eyes::new(&screens[1], &screens[0]),
        Eyes::new(&screens[2], &screens[0]),
        Eyes::new(&screens[3], &screens[1]),
    ];
    let started = tokio::time::Instant::now();
    let now = move || NOW + started.elapsed().as_secs();
    let at = |side, person| Meeting {
        session: SESSION,
        side,
        person,
        now: &now,
    };
    let meetings = [
        at(Side::A, &people[0]),
        at(Side::B, &people[1]),
        at(Side::B, &people[2]),
        at(Side::A, &people[3]),
    ];
    let (on_mac, on_windows, with_mac, with_windows) = tokio::join!(
        join(&lists[0], &mut mac, &meetings[0]),
        join(&lists[1], &mut windows, &meetings[1]),
        join(&lists[2], &mut to_mac, &meetings[2]),
        join(&lists[3], &mut to_windows, &meetings[3]),
    );
    let wrong = Err(JoinError::Exchange(Failure::WrongNumber));
    assert_eq!((on_mac, on_windows), (wrong, wrong));
    assert!(with_mac.is_err() && with_windows.is_err());
    assert_eq!((safes[0].accepted.get(), safes[1].accepted.get()), (0, 0));
    assert_eq!((safes[2].accepted.get(), safes[3].accepted.get()), (1, 1));
    assert!(safes.iter().all(|safe| safe.made.borrow().is_empty()));
}

pub(crate) type List = Mutex<Roster<Rc<Safe>>>;

pub(crate) type Vouches = (Rc<Safe>, Duration);

pub(crate) async fn joins<K: JoinKeys>(
    (here, vouches): (&Mutex<Roster<K>>, Option<Vouches>),
    there: &List,
    now: &(dyn Fn() -> u64 + Sync),
) -> [Result<MachineId, JoinError>; 2] {
    let (mine, theirs): (Screen, Screen) = Default::default();
    let (mut line, mut other) = pair_of_lines();
    let mut person = Eyes::new(&mine, &theirs);
    person.vouches = vouches;
    let far = Eyes::new(&theirs, &mine);
    let at_here = Meeting {
        session: SESSION,
        side: Side::A,
        person: &person,
        now,
    };
    let at_there = Meeting {
        session: SESSION,
        side: Side::B,
        person: &far,
        now,
    };
    tokio::join!(
        join(here, &mut line, &at_here),
        join(there, &mut other, &at_there)
    )
    .into()
}

#[tokio::test(start_paused = true)]
async fn the_second_controller_only_enters_with_the_yes_of_the_first_and_in_time() {
    let refused = JoinError::NotVouched(NotVouched::SaidNo);
    let late = JoinError::Exchange(Failure::Expired);
    for (vouches, after, end) in [
        (true, 1, None),
        (false, 1, Some(refused)),
        (true, LASTS_SECONDS + 1, Some(late)),
    ] {
        let folders = [(); 3].map(|()| Folder::new());
        let safes = [Role::Receives, Role::Controls, Role::Controls].map(Safe::new);
        let lists = [0, 1, 2].map(|at| list_of(&folders[at], &safes[at]));
        let started = tokio::time::Instant::now();
        let clock = move || NOW + started.elapsed().as_secs();
        let first = safes[1].identity();
        assert_eq!(
            joins((&lists[0], None), &lists[1], &clock).await[0],
            Ok(first)
        );
        let said = held(&lists[0]).transcript_of(first).unwrap();
        assert_eq!(held(&lists[0]).bridged().get(&first), None);
        held(&lists[0]).met(first, &said, clock()).unwrap();
        let bridged = held(&lists[0]).bridged().remove(&first).unwrap();
        assert_eq!((bridged.there, bridged.exchange), (Role::Controls, said));
        assert!(
            held(&lists[0])
                .bridge_names()
                .any(|name| name == bridged.name)
        );
        let by = vouches.then(|| (Rc::clone(&safes[1]), Duration::from_secs(after)));
        let [here, there] = joins((&lists[0], by), &lists[2], &clock).await;
        assert_eq!((here.err(), there.err()), (end, end));
        let count = |at: usize| held(&lists[at]).bridge_names().count();
        let is_in = usize::from(end.is_none());
        assert_eq!((count(0), count(2)), (1 + is_in, is_in));
        assert_eq!(safes[2].made.borrow().len(), is_in);
    }
}

#[tokio::test(start_paused = true)]
async fn a_join_left_halfway_frees_the_place_and_never_held_the_list() {
    let (folder, safe) = (Folder::new(), Safe::new(Role::Controls));
    let list = list_of(&folder, &safe);
    let (mut line, mut other) = pair_of_lines();
    let screens: [Screen; 2] = Default::default();
    let person = Eyes::new(&screens[0], &screens[1]);
    let meeting = Meeting {
        session: SESSION,
        side: Side::A,
        person: &person,
        now: &|| NOW,
    };
    let watch = async {
        assert!(other.receive().await.is_some());
        assert_eq!(safe.made.borrow().len(), 1);
        let stranger = Computer::new(Role::Controls).card().identity;
        let mut list = list.try_lock().unwrap();
        assert_eq!(list.can_join(), Err(RosterError::AlreadyJoining));
        assert_eq!(list.forget(stranger), Err(RosterError::NotThere));
    };
    tokio::select! {
        biased;
        end = join(&list, &mut line, &meeting) => panic!("{end:?}"),
        () = watch => {}
    }
    assert_eq!(held(&list).can_join(), Ok(()));
    assert_eq!(held(&list).keys_to_delete(), Ok(Vec::new()));
    assert!(safe.made.borrow().is_empty());
}

#[tokio::test(start_paused = true)]
async fn with_bridges_and_no_order_key_no_other_is_made_in_silence() {
    let folders = [(); 3].map(|()| Folder::new());
    let safes = [(); 3].map(|()| Safe::new(Role::Controls));
    let lists = [0, 1, 2].map(|at| list_of(&folders[at], &safes[at]));
    let clock = || NOW;
    assert!(joins((&lists[0], None), &lists[1], &clock).await[0].is_ok());
    safes[0].lost_orders.set(true);
    let (mut line, _other) = pair_of_lines();
    let screens: [Screen; 2] = Default::default();
    let person = Eyes::new(&screens[0], &screens[1]);
    let meeting = Meeting {
        session: SESSION,
        side: Side::A,
        person: &person,
        now: &clock,
    };
    let refused = join(&lists[0], &mut line, &meeting).await;
    assert_eq!(refused, Err(JoinError::NoOrderKey));
    assert_eq!(
        safes[0].made.borrow().len(),
        1,
        "only the key of the first bridge"
    );
}

#[tokio::test(start_paused = true)]
async fn a_key_that_was_not_kept_puts_nobody_in_the_list() {
    let folders = [(); 2].map(|()| Folder::new());
    let safes = [(); 2].map(|()| Safe::new(Role::Controls));
    let lists = [0, 1].map(|at| list_of(&folders[at], &safes[at]));
    safes[0].cannot_keep.set(true);
    let [here, _there] = joins((&lists[0], None), &lists[1], &|| NOW).await;
    assert_eq!(here, Err(JoinError::NoKey));
    assert!(!lists[0].lock().unwrap().has_bridges());
    assert!(safes[0].made.borrow().is_empty(), "the key is gone too");
}

#[tokio::test(start_paused = true)]
async fn a_box_that_failed_is_not_a_person_who_said_no() {
    for (why, end) in [
        (NoYes::SaidNo, JoinError::NotAccepted),
        (NoYes::Failed, JoinError::BoxFailed),
    ] {
        let folders = [(); 2].map(|()| Folder::new());
        let safes = [(); 2].map(|()| Safe::new(Role::Controls));
        let lists = [0, 1].map(|at| list_of(&folders[at], &safes[at]));
        safes[0].gives_no_yes.set(Some(why));
        let [here, _there] = joins((&lists[0], None), &lists[1], &|| NOW).await;
        assert_eq!(here, Err(end));
        assert!(!lists[0].lock().unwrap().has_bridges());
    }
}

#[tokio::test(start_paused = true)]
async fn cut_anywhere_near_the_end_nobody_is_half_joined_and_joining_again_works() {
    for roles in [
        [Role::Controls, Role::Controls],
        [Role::Controls, Role::Receives],
    ] {
        for (side, at) in [(0, 1), (1, 1), (0, 2), (1, 2)] {
            let ends = run(roles, (Meddling::Cuts, side, at), [false, false]).await;
            let joined = ends.results.iter().filter(|end| end.is_ok()).count();
            assert!(joined < 2, "{side} {at}");
            let lists = [0, 1].map(|at| list_of(&ends.folders[at], &ends.safes[at]));
            for list in &lists {
                assert_eq!(held(list).peers().machines().count(), 0, "no orders");
            }
            let again = joins((&lists[0], None), &lists[1], &|| NOW).await;
            for here in [0, 1] {
                let other = ends.safes[1 - here].identity();
                assert_eq!(again[here], Ok(other), "{side} {at}");
                let waiting: Vec<_> = held(&lists[here]).waiting(NOW).collect();
                assert_eq!(waiting, [other]);
                let names = held(&lists[here]).bridge_names().count();
                assert_eq!(names, 1);
                let keys = ends.safes[here].made.borrow().len();
                let is_asked = usize::from(roles[here] == Role::Controls);
                assert_eq!(keys, is_asked, "the key of the half one is gone");
            }
        }
    }
}
