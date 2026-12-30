use std::collections::BTreeSet;
use std::sync::atomic::AtomicU64;
use std::time::UNIX_EPOCH;

use super::*;
use crate::join::tests::{Computer, NOW, joined};
use crate::join::{Accepting, Asks, LASTS_SECONDS, Proof};
use crate::joining::JoinKeys;
use crate::members::{Book, Leaving};
use crate::order::LIST_HEADER;
use crate::roster::tests::Folder;
use crate::roster::{CouldNotAsk, Keys, Roster};

#[derive(Clone)]
struct Locker(Arc<Computer>);

impl Keys for Locker {
    fn asks(&self) -> Asks {
        Asks::APerson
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
        assert!(text.starts_with(LIST_HEADER));
        let signed = self.0.orders.sign(&SystemRandom::new(), text.as_bytes());
        Some(signed.ok()?.as_ref().to_vec())
    }
}

impl JoinKeys for Locker {
    async fn make_confirm(&self, _name: &str) -> Option<Option<ConfirmKey>> {
        None
    }

    async fn accept(&self, _name: &str, _joining: &Accepting) -> Option<Vec<u8>> {
        None
    }

    async fn keep_confirm(&self, _name: &str) -> bool {
        true
    }

    fn delete_confirm(&self, _name: &str) -> bool {
        true
    }
}

impl OrderSigner for Locker {
    async fn sign(&self, order: &Unsigned) -> Option<[u8; 64]> {
        let text = order.text();
        let signed = self.0.orders.sign(&SystemRandom::new(), text.as_bytes());
        signed.ok()?.as_ref().try_into().ok()
    }
}

type Told = Arc<Mutex<Vec<(BTreeSet<MachineId>, bool)>>>;

struct Side {
    folder: Folder,
    keys: Locker,
    host: Arc<Host>,
    endpoint: Endpoint,
    address: EndpointAddr,
    told: Told,
}

struct Pair {
    sides: [Side; 2],
    clock: Arc<AtomicU64>,
}

impl Side {
    async fn new(
        computer: (Arc<Computer>, SecretKey),
        proof: &Proof,
        clock: &Arc<AtomicU64>,
    ) -> Self {
        let (folder, keys) = (Folder::new(), Locker(computer.0));
        let mut list = Roster::open(&folder.0, Role::Controls, keys.clone()).unwrap();
        list.add("one", proof, None, NOW).unwrap();
        let seconds = Arc::clone(clock);
        let rules = Rules {
            clock: Box::new(move || Moment {
                wall: UNIX_EPOCH + Duration::from_secs(seconds.load(Ordering::Relaxed)),
                ..Moment::now()
            }),
            unproven_addresses: 8,
        };
        let desk = Desk::new(keys.identity(), Role::Controls, list.peers());
        let host = Host::with(
            desk,
            Box::new(Worker::default()),
            Box::new(|_: &str| {}),
            rules,
        );
        let told = Told::default();
        let (heard, guests, other) = (Arc::clone(&told), host.guests(), proof.machine());
        let tell = move |controllers: BTreeSet<MachineId>| {
            let may_order = guests.has(other);
            heard.lock().unwrap().push((controllers, may_order));
        };
        host.keep_members(Box::new(Book::new(
            Arc::new(Mutex::new(list)),
            Box::new(tell),
        )));
        let endpoint = at_home(secured(computer.1, &[], host.guests())).await;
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
        }
    }

    async fn sees(&self, other: &Self) -> Result<Answer, CallError> {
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
    let secret = SecretKey::generate();
    let computer = Computer::of(Role::Controls, &secret.to_bytes());
    (Arc::new(computer), secret)
}

async fn pair(is_same: bool) -> Pair {
    let clock = Arc::new(AtomicU64::new(NOW));
    let (a, b) = (computer(), computer());
    let (of_a, of_b) = joined(&a.0, &b.0);
    let of_b = if is_same { of_b } else { joined(&a.0, &b.0).1 };
    let sides = [
        Side::new(a, &of_a, &clock).await,
        Side::new(b, &of_b, &clock).await,
    ];
    Pair { sides, clock }
}

#[tokio::test]
async fn two_that_wait_give_no_order_until_they_meet_and_then_do() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    assert!(a.sees(&b).await.is_err());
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
    let line = Caller::dial(&a.endpoint, b.address.clone(), &[])
        .await
        .unwrap();
    let said = a.host.transcript_for_tests(b.keys.identity());
    assert_eq!(line.same_bridge(said).await, Ok(said));
    assert!(b.has(&a) && !a.has(&b));
    assert_eq!(a.goes_to_meet(&b).await, Ok(()));
    assert!(a.has(&b));
}

#[tokio::test]
async fn one_that_leaves_is_cut_and_out_of_the_list_on_the_disk() {
    for how in [Leaving::Forgotten, Leaving::TakenOut] {
        let Pair { sides: [a, b], .. } = pair(true).await;
        a.goes_to_meet(&b).await.unwrap();
        assert!(b.host.leave(a.keys.identity(), how));
        assert!(!b.has(&a));
        assert!(a.sees(&b).await.is_err());
        assert_eq!(b.told.lock().unwrap().last().unwrap().0, BTreeSet::new());
        let kept = std::fs::read_to_string(b.folder.0.join("computers.json")).unwrap();
        assert!(kept.contains("\\\"bridges\\\":[]"));
        let is_forgotten = !kept.contains("\\\"forgotten\\\":[]");
        assert_eq!(is_forgotten, how == Leaving::Forgotten);
    }
}
