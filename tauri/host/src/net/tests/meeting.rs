use std::cell::Cell;
use std::collections::BTreeSet;
use std::pin::Pin;
use std::sync::atomic::AtomicU64;
use std::time::UNIX_EPOCH;

use super::*;
use crate::computers::keep_telling;
use crate::forgetting::{Notice, notice_text};
use crate::hands::{Lost, Orders};
use crate::join::tests::{Computer, NOW, joined};
use crate::join::{Accepting, Asks, LASTS_SECONDS, Proof};
use crate::joining::JoinKeys;
use crate::link::ToBridge;
use crate::members::{Book, Leaving, Members, Transcript};
use crate::names::Names;
use crate::net::Road;
use crate::order::is_list_text;
use crate::roads::Bridges;
use crate::roster::tests::Folder;
use crate::roster::{CouldNotAsk, Keys, Roster, RosterError};
use crate::signing::NoYes;
use crate::starting_again::{Again, MayGo};
use crate::uses::{Uses, Went, What};
use crate::vouching::giving::ToVouch;

#[derive(Clone)]
struct Locker(Arc<Computer>);

impl Keys for Locker {
    fn asks(&self) -> Asks {
        match self.0.role {
            Role::Controls => Asks::APerson,
            Role::Receives => Asks::TheTerminal,
        }
    }

    fn identity(&self) -> MachineId {
        self.0.card().identity
    }

    fn orders(&self) -> Result<Option<OrderKey>, CouldNotAsk> {
        Ok(self.0.card().orders)
    }

    fn confirms(&self, _bridge: &str) -> Result<Option<ConfirmKey>, CouldNotAsk> {
        Ok(self.0.card().confirms)
    }

    fn sign_list(&self, text: &str) -> Option<Vec<u8>> {
        assert!(is_list_text(text));
        if self.0.role == Role::Receives {
            return Some(self.0.sign(text));
        }
        let signed = self.0.orders.sign(&SystemRandom::new(), text.as_bytes());
        Some(signed.ok()?.as_ref().to_vec())
    }
}

thread_local! {
    static GIVES_NO_YES: Cell<Option<NoYes>> = const { Cell::new(None) };
}

impl JoinKeys for Locker {
    async fn make_confirm(&self, _name: &str) -> Option<Option<ConfirmKey>> {
        None
    }

    async fn accept(&self, _name: &str, _joining: &Accepting) -> Result<Vec<u8>, NoYes> {
        Err(NoYes::Failed)
    }

    async fn vouch(&self, _name: &str, what: &ToVouch<'_>) -> Result<Vec<u8>, NoYes> {
        GIVES_NO_YES
            .get()
            .map_or_else(|| Ok(self.0.sign(what.text)), Err)
    }

    async fn keep_confirm(&self, _name: &str) -> bool {
        true
    }

    fn delete_confirm(&self, _name: &str) -> bool {
        true
    }

    fn start_again(
        list: &mut Roster<Self>,
        _: Again,
        is_free: MayGo<'_>,
    ) -> Result<(), RosterError> {
        is_free(&BTreeSet::new()).ok_or(RosterError::Moving)?;
        list.was_replaced();
        Ok(())
    }
}

impl OrderSigner for Locker {
    async fn sign(&self, order: &Unsigned) -> Option<[u8; 64]> {
        let text = order.text();
        let signed = self.0.orders.sign(&SystemRandom::new(), text.as_bytes());
        signed.ok()?.as_ref().try_into().ok()
    }
}

mod leaving;
mod marking;
mod standing;
mod touching;
mod visiting;
mod vouching;

type Told = Arc<Mutex<Vec<(BTreeSet<MachineId>, bool)>>>;

struct Side {
    folder: Folder,
    keys: Locker,
    host: Arc<Host>,
    endpoint: Endpoint,
    address: EndpointAddr,
    told: Told,
    bridges: Bridges,
    list: Arc<Mutex<Roster<Locker>>>,
    secret: SecretKey,
}

type Opens = fn(Builder) -> Pin<Box<dyn Future<Output = Endpoint> + Send>>;

struct Pair {
    sides: [Side; 2],
    clock: Arc<AtomicU64>,
}

impl Side {
    async fn new(
        computer: (Arc<Computer>, SecretKey),
        proof: &Proof,
        clock: &Arc<AtomicU64>,
        opens: Opens,
    ) -> Self {
        let (folder, keys) = (Folder::new(), Locker(computer.0));
        let mut list = Roster::open(&folder.0, keys.0.role, keys.clone()).unwrap();
        list.add("one", proof, None, NOW).unwrap();
        drop(list);
        let other = proof.machine();
        Self::at(folder, (keys, computer.1), other, clock, opens).await
    }

    async fn at(
        folder: Folder,
        (keys, secret): (Locker, SecretKey),
        other: MachineId,
        clock: &Arc<AtomicU64>,
        opens: Opens,
    ) -> Self {
        let role = keys.0.role;
        let list = Roster::open(&folder.0, role, keys.clone()).unwrap();
        let seconds = Arc::clone(clock);
        let rules = Rules {
            clock: Box::new(move || Moment {
                wall: UNIX_EPOCH + Duration::from_secs(seconds.load(Ordering::Relaxed)),
                ..Moment::now()
            }),
            unproven_addresses: 8,
        };
        let desk = Desk::new(keys.identity(), role, list.peers());
        let host = Host::with(
            desk,
            Box::new(Worker::default()),
            Box::new(|_: &str| {}),
            rules,
        );
        let told = Told::default();
        let (heard, guests) = (Arc::clone(&told), host.guests());
        let tell = move |controllers: BTreeSet<MachineId>| {
            let may_order = guests.has(other);
            heard.lock().unwrap().push((controllers, may_order));
        };
        let list = Arc::new(Mutex::new(list));
        let book = Book::new(Arc::clone(&list), Box::new(tell));
        let bridges = book.bridges();
        host.keep_members(Box::new(book));
        let endpoint = opens(secured(secret.clone(), &[], host.guests())).await;
        let sockets = endpoint.bound_sockets().into_iter().map(TransportAddr::Ip);
        let address = EndpointAddr::from_parts(endpoint.id(), sockets);
        tokio::spawn(Arc::clone(&host).serve(endpoint.clone()));
        Self {
            folder,
            keys,
            host,
            endpoint,
            address,
            told,
            bridges,
            list,
            secret,
        }
    }

    async fn sees(&self, other: &Self) -> Result<Answer, CallError> {
        let said = self.host.transcript_for_tests(other.keys.identity());
        self.sees_saying(other, said).await
    }

    async fn sees_saying(&self, other: &Self, said: [u8; 32]) -> Result<Answer, CallError> {
        let address = other.address.clone();
        let line = Caller::meet(&self.endpoint, address, &[], said).await?;
        line.see(&self.keys).await
    }

    async fn sees_in_silence(&self, other: &Self) -> Result<Answer, CallError> {
        let line = Caller::dial(&self.endpoint, other.address.clone(), &[]).await?;
        line.see(&self.keys).await
    }

    async fn goes_to_meet(&self, other: &Self) -> Result<(), CallError> {
        let address = other.address.clone();
        self.host.go_meet(&self.endpoint, address, &[]).await
    }

    fn has(&self, other: &Self) -> bool {
        self.host.guests().has(other.keys.identity())
    }
}

fn computer() -> (Arc<Computer>, SecretKey) {
    computer_that(Role::Controls)
}

fn computer_that(role: Role) -> (Arc<Computer>, SecretKey) {
    let secret = SecretKey::generate();
    let computer = Computer::of(role, &secret.to_bytes());
    (Arc::new(computer), secret)
}

async fn pair(is_same: bool) -> Pair {
    pair_that(is_same, |builder| Box::pin(at_home(builder))).await
}

async fn pair_that(is_same: bool, opens: Opens) -> Pair {
    pair_of([computer(), computer()], is_same, opens).await
}

async fn pair_of([a, b]: [(Arc<Computer>, SecretKey); 2], is_same: bool, opens: Opens) -> Pair {
    let clock = Arc::new(AtomicU64::new(NOW));
    let (of_a, of_b) = joined(&a.0, &b.0);
    let of_b = if is_same { of_b } else { joined(&a.0, &b.0).1 };
    let sides = [
        Side::new(a, &of_a, &clock, opens).await,
        Side::new(b, &of_b, &clock, opens).await,
    ];
    Pair { sides, clock }
}

#[tokio::test]
async fn two_that_wait_give_no_order_until_they_meet_and_then_do() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    assert!(a.sees_in_silence(&b).await.is_err());
    assert!(!a.has(&b) && !b.has(&a));
    assert_eq!(a.goes_to_meet(&b).await, Ok(()));
    assert!(a.has(&b) && b.has(&a));
    assert!(matches!(a.sees(&b).await, Ok(Answer::Seen(_))));
    assert!(matches!(b.sees(&a).await, Ok(Answer::Seen(_))));
    for (here, there) in [(&a, &b), (&b, &a)] {
        let told = here.told.lock().unwrap();
        let controls = BTreeSet::from([there.keys.identity()]);
        let expected = [(BTreeSet::new(), false), (controls, false)];
        assert_eq!(*told, expected, "told before it may order");
    }
}

#[tokio::test]
async fn a_meeting_over_another_exchange_is_refused_on_both_sides() {
    let Pair { sides: [a, b], .. } = pair(false).await;
    assert_eq!(a.goes_to_meet(&b).await, Err(CallError::NotTheSame));
    assert!(!a.has(&b) && !b.has(&a));
}

#[tokio::test]
async fn after_five_minutes_nobody_meets() {
    let Pair {
        sides: [a, b],
        clock,
    } = pair(true).await;
    clock.store(NOW + LASTS_SECONDS, Ordering::Relaxed);
    assert_eq!(a.goes_to_meet(&b).await, Err(CallError::NotTheSame));
    assert!(!a.has(&b) && !b.has(&a));
}

#[tokio::test]
async fn when_the_answer_is_lost_the_next_try_ends_the_meeting() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    let said = a.host.transcript_for_tests(b.keys.identity());
    let met = Caller::meet(&a.endpoint, b.address.clone(), &[], said).await;
    assert!(met.is_ok());
    assert!(b.has(&a) && !a.has(&b));
    assert_eq!(a.goes_to_meet(&b).await, Ok(()));
    assert!(a.has(&b));
}

#[tokio::test]
async fn one_that_leaves_is_cut_and_out_of_the_list_on_the_disk() {
    for how in [Leaving::Forgotten, Leaving::TakenOut] {
        let Pair { sides: [a, b], .. } = pair(true).await;
        a.goes_to_meet(&b).await.unwrap();
        assert!(b.host.leave(a.keys.identity(), how).await);
        assert!(!b.has(&a));
        assert!(a.sees(&b).await.is_err());
        assert_eq!(b.told.lock().unwrap().last().unwrap().0, BTreeSet::new());
        let kept = std::fs::read_to_string(b.folder.0.join("computers.json")).unwrap();
        assert!(kept.contains("\\\"bridges\\\":[]"));
        let is_forgotten = !kept.contains("\\\"forgotten\\\":{}");
        assert_eq!(is_forgotten, how == Leaving::Forgotten);
    }
}

struct Forges;

impl Confirmer for Forges {
    async fn confirm(&self, _what: &ToConfirm) -> Result<Vec<u8>, NoYes> {
        Ok(vec![7; 64])
    }
}

#[tokio::test]
async fn a_refused_order_is_written_with_the_name_this_computer_gives() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    let uses = Uses::at(&b.folder.0, Box::new(|| NOW));
    b.host.keep_uses(Arc::clone(&uses));
    let names = Names::at(&b.folder.0);
    names.give(a.keys.identity(), "one of mine").unwrap();
    b.host.keep_names(names).await;
    a.goes_to_meet(&b).await.unwrap();
    let said = a.host.transcript_for_tests(b.keys.identity());
    let line = Caller::meet(&a.endpoint, b.address.clone(), &[], said).await;
    let line = line.unwrap();
    assert!(matches!(line.see(&a.keys).await, Ok(Answer::Seen(_))));
    let asked = line.act(&a.keys, Action::Message, "oi").await;
    assert_eq!(asked, Ok(Answer::NeedsConfirmation));
    assert!(uses.all().is_empty());
    let forged = line.act_confirmed(&a.keys, &Forges, Action::Message, "oi");
    assert_eq!(forged.await, Ok(Answer::Refused));
    let all = uses.all();
    assert_eq!((all.len(), all[0].machine), (1, a.keys.identity()));
    assert_eq!(all[0].name.as_deref(), Some("one of mine"));
    let line = &all[0].times[0];
    assert_eq!((line.what, line.went), (What::Wrote, Went::Refused));
}

fn joins_again(here: &Side, proof: &Proof, name: &str) {
    here.list
        .lock()
        .unwrap()
        .add(name, proof, None, NOW)
        .unwrap();
    here.host.joined(proof.machine());
}

impl Side {
    async fn stops_one_at(&self, other: &Self) -> Result<Outcome, Lost> {
        let bridged = self.bridges.of(other.keys.identity()).unwrap();
        let road = Road::new(
            self.endpoint.clone(),
            other.address.clone(),
            Vec::new(),
            bridged.there,
            self.keys.clone(),
            self.keys.clone(),
        );
        let road = road.of_bridge(self.bridges.clone(), bridged);
        road.order(Action::Stop, "", &|| false).await
    }
}

impl Confirmer for Locker {
    async fn confirm(&self, _what: &ToConfirm) -> Result<Vec<u8>, NoYes> {
        unreachable!("the person was asked")
    }
}

#[tokio::test]
async fn with_one_bridge_here_and_another_there_no_order_passes_until_they_join_again() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    let (of_a, _) = joined(&a.keys.0, &b.keys.0);
    joins_again(&a, &of_a, "two");
    assert!(!a.has(&b) && a.bridges.of(b.keys.identity()).is_none());
    assert_eq!(b.stops_one_at(&a).await, Err(Lost::JoinAgain));
    assert_eq!(a.goes_to_meet(&b).await, Err(CallError::NotTheSame));
    let (of_a, of_b) = joined(&a.keys.0, &b.keys.0);
    joins_again(&a, &of_a, "three");
    joins_again(&b, &of_b, "two");
    assert_eq!(a.goes_to_meet(&b).await, Ok(()));
    assert!(matches!(b.sees(&a).await, Ok(Answer::Seen(_))));
    assert!(matches!(a.sees(&b).await, Ok(Answer::Seen(_))));
}

#[tokio::test]
async fn every_line_says_the_exchange_before_any_order() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    assert!(a.sees_in_silence(&b).await.is_err());
    let another = a.sees_saying(&b, [7; 32]).await;
    assert_eq!(another, Err(CallError::NotTheSame));
    assert!(matches!(a.sees(&b).await, Ok(Answer::Seen(_))));
}

struct LeavesMeanwhile {
    host: Arc<Host>,
    peer: Peer,
    leaving: Arc<Mutex<Option<std::thread::JoinHandle<bool>>>>,
}

impl Members for LeavesMeanwhile {
    fn waiting(&self, _now: u64) -> Vec<MachineId> {
        Vec::new()
    }

    fn transcript_of(&self, _machine: MachineId) -> Option<Transcript> {
        Some([7; 32])
    }

    fn met(&self, machine: MachineId, _: &Transcript, _: u64) -> Result<Peer, RosterError> {
        let host = Arc::clone(&self.host);
        let leaves = move || host.show_out(machine, Leaving::Forgotten);
        let leaving = std::thread::spawn(leaves);
        std::thread::sleep(Duration::from_millis(200));
        *self.leaving.lock().unwrap() = Some(leaving);
        Ok(self.peer.clone())
    }

    fn leave(&self, machine: MachineId, _how: Leaving) -> Result<Vec<MachineId>, RosterError> {
        Ok(vec![machine])
    }
}

#[tokio::test]
async fn one_forgotten_while_it_meets_does_not_come_back_in() {
    let house = House::new().await;
    let (stranger, leaving) = (SecretKey::generate(), Arc::default());
    let peer = Peer {
        orders: Some(house.key.public()),
        confirms: None,
    };
    house.host.keep_members(Box::new(LeavesMeanwhile {
        host: Arc::clone(&house.host),
        peer,
        leaving: Arc::clone(&leaving),
    }));
    let machine = id_of(&stranger);
    house.host.expect(machine);
    let door = house.door(stranger).await;
    let address = house.address.clone();
    let _met = Caller::meet(&door, address.clone(), &[], [7; 32]).await;
    let left = loop {
        if let Some(left) = leaving.lock().unwrap().take() {
            break left;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    assert!(left.join().unwrap());
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!house.host.guests().has(machine));
    assert!(Caller::meet(&door, address, &[], [7; 32]).await.is_err());
}

#[test]
fn a_bridge_cut_and_not_saved_never_comes_back_with_another() {
    let [here, b, c] = [(); 3].map(|()| computer());
    let (with_b, with_c) = (joined(&here.0, &b.0).0, joined(&here.0, &c.0).0);
    let (folder, keys) = (Folder::new(), Locker(here.0));
    let mut list = Roster::open(&folder.0, Role::Controls, keys).unwrap();
    for (name, proof) in [("one", &with_b), ("two", &with_c)] {
        list.add(name, proof, None, NOW).unwrap();
    }
    let told = Arc::new(Mutex::new(BTreeSet::new()));
    let heard = Arc::clone(&told);
    let tell = Box::new(move |controllers| *heard.lock().unwrap() = controllers);
    let book = Book::new(Arc::new(Mutex::new(list)), tell);
    let bridges = book.bridges();
    let (b, c) = (with_b.machine(), with_c.machine());
    let meets = |machine| {
        let said = book.transcript_of(machine).unwrap();
        book.met(machine, &said, NOW).unwrap();
    };
    meets(b);
    assert!(bridges.of(b).is_some() && told.lock().unwrap().contains(&b));
    let in_the_way = folder.0.join("computers.json.next");
    std::fs::create_dir(&in_the_way).unwrap();
    assert!(book.leave(b, Leaving::Forgotten).is_err());
    assert_eq!(bridges.of(b), None);
    std::fs::remove_dir(&in_the_way).unwrap();
    meets(c);
    assert!(bridges.of(c).is_some());
    assert_eq!(bridges.of(b), None);
    assert_eq!(*told.lock().unwrap(), BTreeSet::from([c]));
    assert_eq!(book.leave(b, Leaving::Forgotten), Ok(vec![b]));
    assert_eq!((bridges.of(b), book.transcript_of(b)), (None, None));
}

#[test]
fn one_taken_out_twice_can_still_join_again() {
    let (here, other) = (computer(), computer());
    let proof = joined(&here.0, &other.0).0;
    let (folder, keys) = (Folder::new(), Locker(here.0.clone()));
    let list = Roster::open(&folder.0, Role::Controls, keys).unwrap();
    let list = Arc::new(Mutex::new(list));
    let book = Book::new(Arc::clone(&list), Box::new(|_| {}));
    let bridges = book.bridges();
    let machine = proof.machine();
    let joins = |name, proof: &Proof| {
        list.lock().unwrap().add(name, proof, None, NOW).unwrap();
        let said = book.transcript_of(machine).unwrap();
        book.met(machine, &said, NOW).unwrap();
    };
    joins("one", &proof);
    assert_eq!(book.leave(machine, Leaving::TakenOut), Ok(vec![machine]));
    let again = book.leave(machine, Leaving::TakenOut);
    assert_eq!(again, Err(RosterError::NotThere));
    joins("two", &joined(&here.0, &other.0).0);
    assert_eq!(bridges.of(machine).unwrap().name, "two");
}

#[tokio::test]
async fn the_bridge_is_told_of_every_change_and_never_twice_the_same() {
    let Pair {
        sides: [a, b],
        clock,
    } = pair(true).await;
    let (there, told) = (b.keys.identity(), Arc::new(Mutex::new(Vec::new())));
    let heard = Arc::clone(&told);
    let tells = move |what| {
        let ToBridge::Computers(all) = what else {
            return;
        };
        let short = all.iter().map(|it| (it.machine, it.waiting)).collect();
        heard.lock().unwrap().push(short);
    };
    let telling = keep_telling(Arc::clone(&a.host), a.bridges.seen(), tells);
    let telling = tokio::spawn(telling);
    let hears = async |count: usize| {
        let all = async {
            while told.lock().unwrap().len() < count {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        let is_soon = tokio::time::timeout(Duration::from_secs(20), all).await;
        assert!(is_soon.is_ok(), "{count}");
    };
    hears(1).await;
    a.goes_to_meet(&b).await.unwrap();
    hears(2).await;
    a.bridges.put(a.list.lock().unwrap().bridged());
    let (of_a, _) = joined(&a.keys.0, &b.keys.0);
    joins_again(&a, &of_a, "two");
    hears(3).await;
    a.bridges.put(a.list.lock().unwrap().bridged());
    tokio::time::sleep(Duration::from_millis(300)).await;
    clock.store(NOW + LASTS_SECONDS, Ordering::Relaxed);
    hears(4).await;
    telling.abort();
    let all: Vec<Vec<(MachineId, bool)>> = told.lock().unwrap().clone();
    let (waits, met) = (vec![(there, true)], vec![(there, false)]);
    assert_eq!(all, [waits.clone(), met, waits, Vec::new()]);
}

struct Finger(Locker);

impl Confirmer for Finger {
    async fn confirm(&self, what: &ToConfirm) -> Result<Vec<u8>, NoYes> {
        let signed = self
            .0
            .0
            .confirms
            .sign(&SystemRandom::new(), what.text().as_bytes());
        Ok(signed.unwrap().as_ref().to_vec())
    }
}

#[tokio::test]
async fn joining_again_drops_the_pass_of_the_day() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    let agents = async || {
        let said = a.host.transcript_for_tests(b.keys.identity());
        let line = Caller::meet(&a.endpoint, b.address.clone(), &[], said).await;
        let line = line.unwrap();
        let seen = line.act(&a.keys, Action::Agents, "").await.unwrap();
        (line, seen)
    };
    let (line, before) = agents().await;
    assert_eq!(before, Answer::NeedsPass);
    let finger = Finger(a.keys.clone());
    let passed = line.day_pass(&finger, Role::Controls.pass()).await;
    assert_eq!(passed, Ok(Answer::PassTaken));
    assert_ne!(agents().await.1, Answer::NeedsPass);
    let (of_a, of_b) = joined(&a.keys.0, &b.keys.0);
    joins_again(&a, &of_a, "two");
    joins_again(&b, &of_b, "two");
    a.goes_to_meet(&b).await.unwrap();
    assert_eq!(agents().await.1, Answer::NeedsPass);
}

fn both_know(sides: [&Side; 2], third: &Computer) -> MachineId {
    for side in sides {
        let (proof, _) = joined(&side.keys.0, third);
        let mut list = side.list.lock().unwrap();
        list.add("third", &proof, None, NOW).unwrap();
        list.met(proof.machine(), &proof.transcript().unwrap(), NOW)
            .unwrap();
        drop(list);
        side.host.joined(proof.machine());
        side.host.guests().add(proof.machine());
    }
    third.card().identity
}

#[tokio::test]
async fn the_other_forgets_too_and_the_first_knows_who_was_not_told() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    let there = b.keys.identity();
    let gone = both_know([&a, &b], &computer().0);
    assert!(b.host.guests().has(gone) && !a.host.has_to_tell(there));
    assert!(a.host.leave(gone, Leaving::Forgotten).await);
    let missing = a.host.not_told().await;
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].machine, gone);
    assert_eq!(missing[0].not_told, BTreeSet::from([there]));
    let address = b.address.clone();
    let told = a.host.go_tell(&a.endpoint, address, &[]).await;
    assert_eq!(told, Ok(()));
    assert!(!b.host.guests().has(gone) && b.bridges.of(gone).is_none());
    assert!(b.list.lock().unwrap().has_forgotten(gone));
    assert!(a.host.gone().await[0].is_from_here);
    assert!(b.host.not_told().await.is_empty() && !b.host.gone().await[0].is_from_here);
    assert!(a.host.not_told().await.is_empty());
    assert!(!a.host.has_to_tell(there) && !b.host.has_to_tell(a.keys.identity()));
    assert!(matches!(a.sees(&b).await, Ok(Answer::Seen(_))));
}

#[tokio::test]
async fn a_disk_that_refuses_the_notice_still_cuts_the_forgotten_one() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    let there = b.keys.identity();
    let gone = both_know([&a, &b], &computer().0);
    assert!(a.host.leave(gone, Leaving::Forgotten).await);
    let in_the_way = b.folder.0.join("computers.json.next");
    std::fs::create_dir(&in_the_way).unwrap();
    let tells = || a.host.go_tell(&a.endpoint, b.address.clone(), &[]);
    let _ = tells().await;
    assert!(!b.host.guests().has(gone) && b.bridges.of(gone).is_none());
    assert_eq!(a.host.not_told().await[0].not_told, BTreeSet::from([there]));
    std::fs::remove_dir(&in_the_way).unwrap();
    assert_eq!(tells().await, Ok(()));
    assert!(a.host.not_told().await.is_empty());
}

fn word(by: &Arc<Computer>, gone: MachineId) -> Notice {
    let text = notice_text(by.card().identity, gone);
    let signed = Locker(Arc::clone(by)).sign_list(&text).unwrap();
    let signature = Base64Bytes(signed.try_into().unwrap());
    Notice { gone, signature }
}

#[tokio::test]
async fn one_forgotten_learns_it_at_the_door_after_saying_who_it_forgot() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    let (ours, theirs) = (a.keys.identity(), b.keys.identity());
    let thief = computer().0;
    let stolen = both_know([&a, &b], &thief);
    assert!(b.host.hear_one(stolen, &word(&thief, ours)).is_some());
    assert!(!b.has(&a));
    assert!(a.host.leave(stolen, Leaving::Forgotten).await);
    assert_eq!(a.sees(&b).await, Err(CallError::Forgotten));
    let told = a.host.go_tell(&a.endpoint, b.address.clone(), &[]).await;
    assert_eq!(told, Ok(()));
    let has_forgotten = |machine| b.list.lock().unwrap().has_forgotten(machine);
    assert!(has_forgotten(stolen) && has_forgotten(ours));
    assert!(b.bridges.of(stolen).is_none() && !b.host.guests().has(stolen));
    assert_eq!(a.host.forgotten_by().await, [theirs]);
    assert!(a.bridges.of(theirs).is_none());
}

#[tokio::test]
async fn one_shown_out_gives_no_order_and_is_told_why() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    assert!(b.host.leave(a.keys.identity(), Leaving::Forgotten).await);
    let line = Caller::knock(&a.endpoint, b.address.clone(), &[]).await;
    assert!(line.unwrap().see(&a.keys).await.is_err());
    assert_eq!(a.stops_one_at(&b).await, Err(Lost::Forgotten));
    let there = b.keys.identity();
    assert!(a.bridges.has_shut_us_out(there));
    let of_a = a.host.go_tell(&a.endpoint, b.address.clone(), &[]).await;
    assert_eq!(of_a, Ok(()));
    assert_eq!(a.host.forgotten_by().await, [there]);
    assert!(a.bridges.of(there).is_none() && !a.has(&b));
}

#[tokio::test]
async fn one_that_starts_again_has_no_bridge_left_open() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    let there = b.keys.identity();
    let refused = a
        .host
        .start_again(Again::WasForgotten, Box::new(|_: &_| None))
        .await;
    assert_eq!(refused, Err(RosterError::Moving));
    assert!(a.bridges.of(there).is_some() && a.has(&b));
    assert_eq!(
        a.host
            .start_again(Again::WasForgotten, Box::new(|_: &_| Some(Vec::new())))
            .await,
        Ok(())
    );
    assert!(a.bridges.machines().is_empty() && !a.has(&b));
    assert!(b.sees(&a).await.is_err());
    assert!(!a.host.leave(there, Leaving::Forgotten).await);
}

struct StartsOver;

impl Members for StartsOver {
    fn waiting(&self, _now: u64) -> Vec<MachineId> {
        Vec::new()
    }

    fn transcript_of(&self, _machine: MachineId) -> Option<Transcript> {
        None
    }

    fn met(&self, _: MachineId, _: &Transcript, _: u64) -> Result<Peer, RosterError> {
        Err(RosterError::NotThere)
    }

    fn leave(&self, _: MachineId, _: Leaving) -> Result<Vec<MachineId>, RosterError> {
        Err(RosterError::NotThere)
    }

    fn start_again(&self, _: Again, may_go: MayGo<'_>) -> Result<BTreeSet<MachineId>, RosterError> {
        may_go(&BTreeSet::new())
            .map(|_| BTreeSet::new())
            .ok_or(RosterError::Moving)
    }
}

#[tokio::test]
async fn an_order_under_way_holds_the_start_over_even_with_a_yes() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let caller = house.call(&endpoint).await.unwrap();
    let passed = caller.day_pass(&house.finger, Allows::LookAndStop).await;
    assert_eq!(passed, Ok(Answer::PassTaken));
    let says_yes = || Box::new(|_: &_| Some(Vec::new()));
    let starts = || house.host.start_again(Again::SwitchesAccount, says_yes());
    let (told, ()) = tokio::join!(caller.act(&house.key, Action::Stop, "{}"), async {
        house.work.began.notified().await;
        house.host.keep_members(Box::new(StartsOver));
        assert_eq!(starts().await, Err(RosterError::Moving));
        house.work.go.notify_one();
    });
    assert!(told.is_ok());
    assert_eq!(starts().await, Ok(()));
}
