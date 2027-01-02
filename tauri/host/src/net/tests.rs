use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use iroh::endpoint::{Builder, Connection};
use iroh::{Endpoint, EndpointAddr, RelayUrl, SecretKey, TransportAddr};
use rustls::crypto::{CryptoProvider, aws_lc_rs as tls};
use tokio::sync::Notify;

use super::caller::NoPiece;
use super::host::{ORDERS_PER_PEER, Rules};
use super::origin::{Origin, PER_ORIGIN};
use super::{
    ALPN, Answer, CallError, Caller, FORGOTTEN, Guests, Host, NEWER_LINE, NOT_AN_ORDER, PATIENCE,
    Refused, Tally, UNKNOWN_MACHINE, WEAK_GROUP, group_of, machine_of, secured,
};
use crate::confirm::{Allows, ConfirmKey, Role};
use crate::crossing::ledger::CrossingId;
use crate::crossing::parcel::PIECE;
use crate::desk::{Desk, Moment, NONCE_LIFE};
use crate::hands::{Doing, Hands, Kept, Outcome, Piece, Still, Stopped, Why};
use crate::order::{Action, Base64Bytes, MAX_ORDER_BYTES, Nonce, Order, signed_text};
use crate::peers::{MachineId, OrderKey, Peer, Peers};
use crate::signing::{Confirmer, NoYes, OrderSigner, ToConfirm, Unsigned};
use crate::uses::{Road as Way, Uses, Went, What};

struct TestKey(EcdsaKeyPair, Vec<u8>);

impl TestKey {
    fn new() -> Self {
        let rng = SystemRandom::new();
        let bytes = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap();
        Self::of(bytes.as_ref())
    }

    fn of(bytes: &[u8]) -> Self {
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, bytes).unwrap();
        Self(pair, bytes.to_vec())
    }

    fn again(&self) -> Self {
        Self::of(&self.1)
    }
}

impl TestKey {
    fn public(&self) -> OrderKey {
        OrderKey::new(self.0.public_key().as_ref().try_into().unwrap()).unwrap()
    }
}

impl Confirmer for TestKey {
    async fn confirm(&self, what: &ToConfirm) -> Result<Vec<u8>, NoYes> {
        let signed = self.signs(&what.text());
        signed.map(|it| it.to_vec()).ok_or(NoYes::Failed)
    }
}

struct Nobody(NoYes);

impl Confirmer for Nobody {
    async fn confirm(&self, _what: &ToConfirm) -> Result<Vec<u8>, NoYes> {
        Err(self.0)
    }
}

impl OrderSigner for TestKey {
    async fn sign(&self, order: &Unsigned) -> Option<[u8; 64]> {
        self.signs(&order.text())
    }
}

impl TestKey {
    fn signs(&self, text: &str) -> Option<[u8; 64]> {
        let signature = self.0.sign(&SystemRandom::new(), text.as_bytes()).ok()?;
        signature.as_ref().try_into().ok()
    }
}

fn id_of(identity: &SecretKey) -> MachineId {
    MachineId::new(*identity.public().as_bytes())
}

async fn at_home(builder: Builder) -> Endpoint {
    builder
        .clear_ip_transports()
        .bind_addr("127.0.0.1:0")
        .unwrap()
        .bind()
        .await
        .unwrap()
}

const NOT_YET: Answer = Answer::Outcome(Outcome::NotDone(Why::NotYet));
const STOPPED: Outcome = Outcome::Stopped(Stopped {
    still_listed: false,
});

#[derive(Default)]
struct Work {
    began: Notify,
    go: Notify,
    done: Notify,
    forgotten: Mutex<Vec<MachineId>>,
    is_closed: AtomicBool,
    kept: Mutex<Vec<u8>>,
    still: Mutex<Vec<bool>>,
}

#[derive(Default)]
struct Worker(Arc<Work>);

impl Hands for Worker {
    fn piece<'a>(&'a self, _from: MachineId, _crossing: &'a CrossingId, at: u64) -> Piece<'a> {
        Box::pin(async move {
            let kept = self.0.kept.lock().unwrap();
            let start = usize::try_from(at).unwrap();
            let rest = kept.get(start..).filter(|rest| !rest.is_empty());
            let rest = rest.ok_or(Why::CrossingClosed)?;
            Ok(rest[..rest.len().min(PIECE)].to_vec())
        })
    }

    fn expects(&self, _from: MachineId) -> bool {
        !self.0.is_closed.load(Ordering::Relaxed)
    }

    fn keep<'a>(
        &'a self,
        _from: MachineId,
        _crossing: &'a CrossingId,
        at: u64,
        piece: Vec<u8>,
    ) -> Kept<'a> {
        Box::pin(async move {
            let mut kept = self.0.kept.lock().unwrap();
            if at == kept.len() as u64 {
                kept.extend(piece);
            }
            Ok(kept.len() as u64)
        })
    }

    fn sweep(&self) -> bool {
        true
    }

    fn change(&self, from: MachineId) -> bool {
        self.0.forgotten.lock().unwrap().push(from);
        true
    }

    fn forget(&self, from: MachineId) -> bool {
        self.0.forgotten.lock().unwrap().push(from);
        true
    }

    fn forget_everyone(&self) {}

    fn act<'a>(
        &'a self,
        _from: MachineId,
        action: Action,
        _data: &'a str,
        still: Still<'a>,
    ) -> Doing<'a> {
        Box::pin(async move {
            if action != Action::Stop {
                return Outcome::NotDone(Why::NotYet);
            }
            self.0.began.notify_one();
            self.0.go.notified().await;
            self.0.still.lock().unwrap().push(still());
            self.0.done.notify_one();
            STOPPED
        })
    }
}

struct House {
    host: Arc<Host>,
    address: EndpointAddr,
    there: MachineId,
    mac: SecretKey,
    key: TestKey,
    finger: TestKey,
    work: Arc<Work>,
}

impl House {
    async fn new() -> Self {
        Self::with(Rules {
            clock: Box::new(Moment::now),
            unproven_addresses: 8,
        })
        .await
    }

    async fn with(rules: Rules) -> Self {
        let worker = Worker::default();
        let work = worker.0.clone();
        Self::hosting(rules, Box::new(worker), work).await
    }

    async fn hosting(rules: Rules, worker: Box<dyn Hands>, work: Arc<Work>) -> Self {
        let bound = async |builder| {
            let endpoint = at_home(builder).await;
            let sockets = endpoint.bound_sockets().into_iter().map(TransportAddr::Ip);
            let address = EndpointAddr::from_parts(endpoint.id(), sockets);
            (endpoint, address)
        };
        Self::hosting_at(rules, worker, work, &[], bound).await
    }

    async fn hosting_at(
        rules: Rules,
        worker: Box<dyn Hands>,
        work: Arc<Work>,
        relays: &[RelayUrl],
        bound: impl AsyncFnOnce(Builder) -> (Endpoint, EndpointAddr),
    ) -> Self {
        let (mac, key) = (SecretKey::generate(), TestKey::new());
        let mut peers = Peers::default();
        let point = key.0.public_key().as_ref().try_into().unwrap();
        let finger = TestKey::new();
        let orders = OrderKey::new(point);
        let confirms = Some(ConfirmKey::Enclave(finger.public()));
        peers.add(id_of(&mac), Peer { orders, confirms });
        let identity = SecretKey::generate();
        let there = id_of(&identity);
        let host = Host::with(
            Desk::new(there, Role::Controls, peers),
            worker,
            Box::new(|_: &str| {}),
            rules,
        );
        let (endpoint, address) = bound(secured(identity, relays, host.guests())).await;
        tokio::spawn(Arc::clone(&host).serve(endpoint));
        Self {
            host,
            address,
            there,
            mac,
            key,
            finger,
            work,
        }
    }

    async fn door(&self, identity: SecretKey) -> Endpoint {
        at_home(secured(identity, &[], Guests::new([self.there]))).await
    }

    async fn call(&self, endpoint: &Endpoint) -> Result<Caller, CallError> {
        Caller::dial(endpoint, self.address.clone(), &[]).await
    }

    async fn knock_with_noise(&self) {
        let TransportAddr::Ip(door) = self.address.addrs.first().unwrap() else {
            panic!("the house only has an IP address");
        };
        let socket = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        for number in 0..64u8 {
            let mut packet = vec![number.wrapping_mul(37); 1200];
            packet[..5].copy_from_slice(&[0xC0, 0, 0, 0, 1]);
            packet[5..14].copy_from_slice(&[8, number, 2, 3, 4, 5, 6, 7, 8]);
            packet[14..18].copy_from_slice(&[0, 0, 0x44, 0x9E]);
            socket.send_to(&packet, door).await.unwrap();
        }
    }

    fn order(&self, to: MachineId, nonce: Nonce) -> Order {
        let text = signed_text(id_of(&self.mac), to, Action::See, "", &nonce);
        Order {
            to,
            action: Action::See,
            data: String::new(),
            nonce,
            signature: Base64Bytes(self.key.signs(&text).unwrap()),
            confirmation: None,
        }
    }
}

fn bytes_given(line: &Connection) -> u64 {
    line.stats().frame_tx.stream
}

#[tokio::test]
async fn two_hosts_exchange_a_signed_see_over_ml_kem() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let caller = house.call(&endpoint).await.unwrap();
    assert_eq!(group_of(caller.connection()), Some(super::GROUP));
    for _ in 0..3 {
        let Answer::Seen(seen) = caller.see(&house.key).await.unwrap() else {
            panic!("the host answers what it sees");
        };
        assert_eq!(seen.system, std::env::consts::OS);
    }
}

#[tokio::test]
async fn a_machine_outside_the_list_is_cut_before_it_hears_anything() {
    let house = House::new().await;
    let endpoint = house.door(SecretKey::generate()).await;
    let refused = house.call(&endpoint).await.err();
    assert_eq!(refused, Some(CallError::Closed(Some(UNKNOWN_MACHINE))));
}

#[tokio::test]
async fn a_repeated_an_unsigned_and_a_misaddressed_order_are_refused() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let caller = house.call(&endpoint).await.unwrap();
    let first = house.order(house.there, caller.number().await.unwrap());
    assert!(matches!(caller.send(&first).await, Ok(Answer::Seen(_))));
    assert_eq!(caller.send(&first).await, Ok(Answer::Refused));
    assert_eq!(caller.see(&TestKey::new()).await, Ok(Answer::Refused));
    let elsewhere = house.order(MachineId::new([9; 32]), caller.number().await.unwrap());
    assert_eq!(caller.send(&elsewhere).await, Ok(Answer::Refused));
    assert!(matches!(caller.see(&house.key).await, Ok(Answer::Seen(_))));
}

#[tokio::test]
async fn an_order_kept_from_a_line_is_refused_on_the_next_one() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let before = house.call(&endpoint).await.unwrap();
    let kept = house.order(house.there, before.number().await.unwrap());
    before.connection().close(0u32.into(), b"");
    let after = house.call(&endpoint).await.unwrap();
    assert_eq!(group_of(after.connection()), Some(super::GROUP));
    assert_eq!(after.send(&kept).await, Ok(Answer::Refused));
}

#[tokio::test]
async fn forgetting_a_machine_drops_its_line_and_keeps_it_out() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let caller = house.call(&endpoint).await.unwrap();
    house.host.forget(id_of(&house.mac));
    caller.connection().closed().await;
    assert_eq!(
        caller.see(&house.key).await,
        Err(CallError::Closed(Some(FORGOTTEN)))
    );
    let again = house.call(&endpoint).await.err();
    assert_eq!(again, Some(CallError::Closed(Some(UNKNOWN_MACHINE))));
}

fn old_cipher() -> Arc<CryptoProvider> {
    Arc::new(CryptoProvider {
        kx_groups: vec![tls::kx_group::X25519],
        ..tls::default_provider()
    })
}

fn both_ciphers() -> Arc<CryptoProvider> {
    Arc::new(CryptoProvider {
        kx_groups: vec![tls::kx_group::X25519, tls::kx_group::X25519MLKEM768],
        ..tls::default_provider()
    })
}

#[tokio::test]
async fn a_side_that_only_speaks_the_old_cipher_never_gets_a_line() {
    let house = House::new().await;
    let builder = secured(house.mac.clone(), &[], Guests::new([house.there]));
    let endpoint = at_home(builder.crypto_provider(old_cipher())).await;
    let refused = house.call(&endpoint).await.err();
    assert_eq!(refused, Some(CallError::Unreachable));
    let why = endpoint.connect(house.address.clone(), ALPN).await.err();
    assert!(format!("{why:?}").contains("andshake"), "{why:?}");
}

#[tokio::test]
async fn the_dialer_reads_the_group_too_and_says_nothing_over_a_weak_one() {
    let (mac, there) = (SecretKey::generate(), SecretKey::generate());
    let weak = secured(there.clone(), &[], Guests::new([id_of(&mac)]));
    let weak = at_home(weak.crypto_provider(old_cipher())).await;
    let address = EndpointAddr::from_parts(
        weak.id(),
        weak.bound_sockets().into_iter().map(TransportAddr::Ip),
    );
    let listening = tokio::spawn(async move { weak.accept().await.unwrap().await.err() });
    let builder = secured(mac, &[], Guests::new([id_of(&there)]));
    let dialer = at_home(builder.crypto_provider(both_ciphers())).await;
    let refused = Caller::dial(&dialer, address, &[]).await.err();
    assert!(
        matches!(refused, Some(CallError::Distrusted)),
        "{refused:?}"
    );
    assert!(listening.await.unwrap().is_some());
}

#[tokio::test]
async fn a_host_cuts_a_weak_group_with_its_own_code() {
    let (mac, there) = (SecretKey::generate(), SecretKey::generate());
    let host = Host::new(
        Desk::new(id_of(&there), Role::Controls, Peers::default()),
        Box::new(Worker::default()),
        Box::new(|_: &str| {}),
    );
    let builder = secured(there.clone(), &[], host.guests());
    let endpoint = at_home(builder.crypto_provider(old_cipher())).await;
    let address = EndpointAddr::from_parts(
        endpoint.id(),
        endpoint.bound_sockets().into_iter().map(TransportAddr::Ip),
    );
    tokio::spawn(host.serve(endpoint));
    let plain = Endpoint::builder(iroh::endpoint::presets::Empty)
        .crypto_provider(old_cipher())
        .secret_key(mac)
        .relay_mode(iroh::RelayMode::Disabled);
    let plain = at_home(plain).await;
    let line = plain.connect(address, ALPN).await.unwrap();
    line.closed().await;
    assert_eq!(
        super::caller::closed(&line),
        CallError::Closed(Some(WEAK_GROUP))
    );
    assert_eq!(bytes_given(&line), 0);
}

#[tokio::test]
async fn bytes_that_are_no_order_end_the_line() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let caller = house.call(&endpoint).await.unwrap();
    let (mut send, _recv) = caller.connection().open_bi().await.unwrap();
    send.write_all(b"{\"action\":\"shell\"}").await.unwrap();
    send.finish().unwrap();
    caller.connection().closed().await;
    assert_eq!(
        super::caller::closed(caller.connection()),
        CallError::Closed(Some(NOT_AN_ORDER))
    );
}

#[tokio::test]
async fn a_relay_outside_the_list_is_never_dialed() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let ours: RelayUrl = "https://relay.example".parse().unwrap();
    let theirs: RelayUrl = "https://other.example".parse().unwrap();
    let address = house.address.clone().with_relay_url(theirs);
    let refused = Caller::dial(&endpoint, address, &[ours]).await.err();
    assert_eq!(refused, Some(CallError::ForeignRelay));
    assert_eq!(machine_of(&endpoint), id_of(&house.mac));
}

#[tokio::test]
async fn every_line_that_fails_is_counted_by_why_and_never_by_address() {
    let house = House::new().await;
    let endpoint = house.door(SecretKey::generate()).await;
    assert!(house.call(&endpoint).await.is_err());
    house.knock_with_noise().await;
    let mut seen = Tally::default();
    for _ in 0..100 {
        let more = house.host.guests().take_missed();
        seen.strangers += more.strangers;
        seen.unproven += more.unproven;
        if seen.unproven > 0 && seen.strangers > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(seen.strangers, 1);
    assert!(seen.unproven > 0, "{seen:?}");
    let line = seen.line().unwrap();
    assert!(line.contains("1 de computador fora da lista"), "{line}");
    assert!(!line.contains("127.0.0.1"));
    assert_eq!(Tally::default().line(), None);
}

#[tokio::test]
async fn a_line_left_quiet_past_the_deadline_still_takes_the_next_order() {
    let later = Arc::new(AtomicU64::new(0));
    let ahead = Arc::clone(&later);
    let house = House::with(Rules {
        clock: Box::new(move || {
            let skip = Duration::from_secs(ahead.load(Ordering::Relaxed));
            let now = Moment::now();
            Moment {
                awake: now.awake + skip,
                wall: now.wall + skip,
            }
        }),
        unproven_addresses: 8,
    })
    .await;
    let endpoint = house.door(house.mac.clone()).await;
    let caller = house.call(&endpoint).await.unwrap();
    let old = house.order(house.there, caller.number().await.unwrap());
    later.store(2 * NONCE_LIFE.as_secs(), Ordering::Relaxed);
    assert_eq!(caller.send(&old).await, Ok(Answer::Expired));
    assert!(matches!(caller.see(&house.key).await, Ok(Answer::Seen(_))));
    assert_eq!(house.host.guests().take_missed().orders.expired, 1);
}

#[tokio::test]
async fn every_refused_order_is_counted_by_why() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let caller = house.call(&endpoint).await.unwrap();
    assert_eq!(caller.see(&TestKey::new()).await, Ok(Answer::Refused));
    let good = house.order(house.there, caller.number().await.unwrap());
    assert!(matches!(caller.send(&good).await, Ok(Answer::Seen(_))));
    assert_eq!(caller.send(&good).await, Ok(Answer::Refused));
    let elsewhere = house.order(MachineId::new([9; 32]), caller.number().await.unwrap());
    assert_eq!(caller.send(&elsewhere).await, Ok(Answer::Refused));
    let (mut send, _recv) = caller.connection().open_bi().await.unwrap();
    send.write_all(b"{}").await.unwrap();
    send.finish().unwrap();
    caller.connection().closed().await;
    let missed = house.host.guests().take_missed();
    let expected = Refused {
        forged: 1,
        reused: 1,
        misaddressed: 1,
        garbled: 1,
        ..Refused::default()
    };
    assert_eq!(missed.orders, expected);
    assert!(
        missed
            .line()
            .unwrap()
            .contains("Ordens recusadas: 1 com assinatura errada")
    );
}

#[tokio::test]
async fn a_crowd_at_the_door_never_takes_the_place_of_who_is_inside() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let caller = house.call(&endpoint).await.unwrap();
    let all = u32::try_from(house.host.handshakes.available_permits()).unwrap();
    let crowd = house.host.handshakes.acquire_many(all).await.unwrap();
    let newcomer = house.door(house.mac.clone()).await;
    assert!(house.call(&newcomer).await.is_err());
    assert!(house.host.guests().take_missed().full > 0);
    assert!(matches!(caller.see(&house.key).await, Ok(Answer::Seen(_))));
    drop(crowd);
    assert!(house.call(&newcomer).await.is_ok());
}

#[tokio::test]
async fn a_busy_door_asks_for_a_proven_address_and_still_opens() {
    let house = House::with(Rules {
        clock: Box::new(Moment::now),
        unproven_addresses: 0,
    })
    .await;
    house.knock_with_noise().await;
    let endpoint = house.door(house.mac.clone()).await;
    let caller = house.call(&endpoint).await.unwrap();
    assert!(matches!(caller.see(&house.key).await, Ok(Answer::Seen(_))));
    assert_eq!(house.host.guests().take_missed(), Tally::default());
}

#[tokio::test]
async fn a_fifth_line_of_the_same_machine_closes_its_oldest() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let mut lines = Vec::new();
    for _ in 0..5 {
        lines.push(house.call(&endpoint).await.unwrap());
    }
    lines[0].connection().closed().await;
    assert_eq!(
        super::caller::closed(lines[0].connection()),
        CallError::Closed(Some(NEWER_LINE))
    );
    for line in &lines[1..] {
        assert!(matches!(line.see(&house.key).await, Ok(Answer::Seen(_))));
    }
}

#[tokio::test]
async fn one_address_fills_only_its_own_places_at_the_door() {
    let house = House::with(Rules {
        clock: Box::new(Moment::now),
        unproven_addresses: 0,
    })
    .await;
    let endpoint = house.door(house.mac.clone()).await;
    let here = Origin::of_ip("127.0.0.1".parse().unwrap());
    let elsewhere = Origin::of_ip("192.0.2.7".parse().unwrap());
    let others: Vec<_> = (0..PER_ORIGIN)
        .map(|_| house.host.crowd.enter(elsewhere).unwrap())
        .collect();
    assert!(house.call(&endpoint).await.is_ok());
    let ours: Vec<_> = (0..PER_ORIGIN)
        .map_while(|_| house.host.crowd.enter(here))
        .collect();
    assert!(house.call(&endpoint).await.is_err());
    assert!(house.host.guests().take_missed().full > 0);
    drop((ours, others));
    assert!(house.call(&endpoint).await.is_ok());
}

#[tokio::test]
async fn on_a_computer_that_controls_each_open_needs_the_person() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let caller = house.call(&endpoint).await.unwrap();
    let (key, finger, data) = (&house.key, &house.finger, "{\"preset\":\"b1\"}");
    assert_eq!(
        caller.act(key, Action::Open, data).await,
        Ok(Answer::NeedsConfirmation)
    );
    for (why, end) in [
        (NoYes::SaidNo, CallError::NotConfirmed),
        (NoYes::Failed, CallError::BoxFailed),
    ] {
        let nobody = Nobody(why);
        let opened = caller.act_confirmed(key, &nobody, Action::Open, data);
        assert_eq!(opened.await, Err(end));
        let pass = caller.day_pass(&nobody, Allows::Everything).await;
        assert_eq!(pass, Err(end));
    }
    let by_the_order_key = caller.act_confirmed(key, key, Action::Open, data).await;
    assert_eq!(by_the_order_key, Ok(Answer::Refused));
    let by_the_person = caller.act_confirmed(key, finger, Action::Open, data).await;
    assert_eq!(by_the_person, Ok(NOT_YET));
    let missed = house.host.guests().take_missed().orders;
    assert_eq!((missed.unconfirmed, missed.false_confirmation), (1, 1));
}

#[tokio::test]
async fn what_another_computer_asks_is_written_before_it_is_done() {
    let house = House::new().await;
    let folder = crate::roster::tests::Folder::new();
    let uses = Uses::at(&folder.0, Box::new(|| 1_798_000_000));
    house.host.keep_uses(Arc::clone(&uses));
    let endpoint = house.door(house.mac.clone()).await;
    let caller = house.call(&endpoint).await.unwrap();
    let data = "{\"preset\":\"b1\"}";
    let (key, finger) = (&house.key, &house.finger);
    let opened = caller.act_confirmed(key, finger, Action::Open, data).await;
    assert_eq!(opened, Ok(NOT_YET));
    let passed = caller.day_pass(finger, Allows::LookAndStop).await;
    assert_eq!(passed, Ok(Answer::PassTaken));
    assert_eq!(caller.act(key, Action::Agents, "").await, Ok(NOT_YET));
    let went = || -> Vec<_> {
        let all = crate::uses::read(&folder.0, 1_798_000_000);
        let lines = all.into_iter().flat_map(|it| it.times);
        lines.map(|it| (it.what, it.road, it.went)).collect()
    };
    let not_opened = (What::Opened, Way::Direct, Went::NotDone);
    assert_eq!(went(), [not_opened]);
    let (stopped, ()) = tokio::join!(caller.act(key, Action::Stop, "{}"), async {
        house.work.began.notified().await;
        assert!(went().contains(&(What::Stopped, Way::Direct, Went::Unknown)));
        house.work.go.notify_one();
    });
    assert!(matches!(stopped, Ok(Answer::Outcome(_))));
    let now = went();
    assert_eq!(now.len(), 2);
    assert!(now.contains(&not_opened));
    assert!(now.iter().all(|it| it.2 != Went::Unknown));
}

#[tokio::test]
async fn the_list_of_agents_waits_for_the_pass_of_the_day() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let caller = house.call(&endpoint).await.unwrap();
    assert_eq!(
        caller.act(&house.key, Action::Agents, "").await,
        Ok(Answer::NeedsPass)
    );
    let passed = caller.day_pass(&house.finger, Allows::LookAndStop).await;
    assert_eq!(passed, Ok(Answer::PassTaken));
    assert_eq!(
        caller.act(&house.key, Action::Agents, "").await,
        Ok(NOT_YET)
    );
    assert_eq!(
        caller.act(&house.key, Action::Message, "oi").await,
        Ok(Answer::NeedsConfirmation)
    );
}

struct Counting<'a>(&'a TestKey, AtomicU64);

impl Confirmer for Counting<'_> {
    async fn confirm(&self, what: &ToConfirm) -> Result<Vec<u8>, NoYes> {
        self.1.fetch_add(1, Ordering::Relaxed);
        self.0.confirm(what).await
    }
}

#[tokio::test]
async fn an_order_too_big_is_said_before_the_person_is_asked() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let caller = house.call(&endpoint).await.unwrap();
    let finger = Counting(&house.finger, AtomicU64::new(0));
    for data in [
        "a".repeat(MAX_ORDER_BYTES),
        "\"".repeat(MAX_ORDER_BYTES / 2),
    ] {
        let told = caller
            .act_confirmed(&house.key, &finger, Action::Message, &data)
            .await;
        assert_eq!(told, Err(CallError::TooBig));
    }
    assert_eq!(finger.1.load(Ordering::Relaxed), 0);
    let almost = "a".repeat(MAX_ORDER_BYTES - 4096);
    let told = caller
        .act_confirmed(&house.key, &finger, Action::Message, &almost)
        .await;
    assert_eq!(told, Ok(NOT_YET));
    assert_eq!(finger.1.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn what_was_begun_ends_even_when_the_line_falls() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let caller = house.call(&endpoint).await.unwrap();
    let passed = caller.day_pass(&house.finger, Allows::LookAndStop).await;
    assert_eq!(passed, Ok(Answer::PassTaken));
    let (stopping, ()) = tokio::join!(caller.act(&house.key, Action::Stop, "{}"), async {
        house.work.began.notified().await;
        caller.connection().close(0_u32.into(), b"gone");
    });
    assert!(stopping.is_err());
    house.work.go.notify_one();
    let ended = tokio::time::timeout(Duration::from_secs(5), house.work.done.notified()).await;
    assert!(ended.is_ok());
}

#[tokio::test]
async fn an_action_may_take_longer_than_a_number() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let caller = house.call(&endpoint).await.unwrap();
    let passed = caller.day_pass(&house.finger, Allows::LookAndStop).await;
    assert_eq!(passed, Ok(Answer::PassTaken));
    let (told, ()) = tokio::join!(caller.act(&house.key, Action::Stop, "{}"), async {
        house.work.began.notified().await;
        tokio::time::sleep(PATIENCE + Duration::from_secs(1)).await;
        house.work.go.notify_one();
    });
    assert_eq!(told, Ok(Answer::Outcome(STOPPED)));
}

#[tokio::test]
async fn what_ends_after_a_computer_is_forgotten_leaves_nothing_of_it_behind() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let caller = house.call(&endpoint).await.unwrap();
    let passed = caller.day_pass(&house.finger, Allows::LookAndStop).await;
    assert_eq!(passed, Ok(Answer::PassTaken));
    let (_, ()) = tokio::join!(caller.act(&house.key, Action::Stop, "{}"), async {
        house.work.began.notified().await;
        house.host.forget(id_of(&house.mac));
        house.work.go.notify_one();
    });
    let twice = async {
        while house.work.forgotten.lock().unwrap().len() < 2 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let twice = tokio::time::timeout(Duration::from_secs(5), twice).await;
    assert!(twice.is_ok());
    assert_eq!(
        *house.work.forgotten.lock().unwrap(),
        [id_of(&house.mac), id_of(&house.mac)]
    );
}

#[tokio::test]
async fn an_order_under_way_when_the_account_ends_is_not_carried_out_and_nothing_is_thrown_away() {
    for ends in [false, true] {
        let house = House::new().await;
        let endpoint = house.door(house.mac.clone()).await;
        let caller = house.call(&endpoint).await.unwrap();
        let passed = caller.day_pass(&house.finger, Allows::LookAndStop).await;
        assert_eq!(passed, Ok(Answer::PassTaken));
        let (told, ()) = tokio::join!(caller.act(&house.key, Action::Stop, "{}"), async {
            house.work.began.notified().await;
            house.host.closes(ends);
            house.work.go.notify_one();
        });
        assert_eq!(told.is_err(), ends);
        let ended = tokio::time::timeout(Duration::from_secs(5), house.work.done.notified());
        assert!(ended.await.is_ok());
        assert_eq!(*house.work.still.lock().unwrap(), [!ends]);
        assert!(house.work.forgotten.lock().unwrap().is_empty());
        assert_eq!(house.call(&endpoint).await.is_err(), ends);
        house.host.closes(false);
        assert!(house.call(&endpoint).await.is_ok());
    }
}

#[tokio::test]
async fn a_computer_cannot_pile_up_orders_by_calling_again() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let caller = house.call(&endpoint).await.unwrap();
    let passed = caller.day_pass(&house.finger, Allows::LookAndStop).await;
    assert_eq!(passed, Ok(Answer::PassTaken));
    for _ in 0..ORDERS_PER_PEER {
        let caller = house.call(&endpoint).await.unwrap();
        tokio::select! {
            told = caller.act(&house.key, Action::Stop, "{}") => panic!("{told:?}"),
            () = house.work.began.notified() => {}
        }
        caller.connection().close(0_u32.into(), b"gone");
    }
    let caller = house.call(&endpoint).await.unwrap();
    let many = Answer::Outcome(Outcome::NotDone(Why::TooManyOrders));
    assert_eq!(
        caller.act(&house.key, Action::Stop, "{}").await,
        Ok(many.clone())
    );
    house.work.go.notify_one();
    house.work.done.notified().await;
    let freed =
        async { while caller.act(&house.key, Action::Open, "{}").await == Ok(many.clone()) {} };
    let freed = tokio::time::timeout(Duration::from_secs(5), freed).await;
    assert!(freed.is_ok());
}

#[tokio::test]
async fn pieces_go_over_the_line_both_ways_and_whole() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let caller = house.call(&endpoint).await.unwrap();
    let id = CrossingId::new(&"a".repeat(32)).unwrap();
    let whole: Vec<u8> = (0..PIECE * 2 + 7).map(|at| (at % 251) as u8).collect();
    let mut at = 0;
    for piece in whole.chunks(PIECE) {
        at = caller.give_piece(&id, at, piece).await.unwrap();
    }
    assert_eq!(at, whole.len() as u64);
    assert!(*house.work.kept.lock().unwrap() == whole);
    let mut back = Vec::new();
    while back.len() < whole.len() {
        back.extend(caller.piece(&id, back.len() as u64).await.unwrap());
    }
    assert!(back == whole);
    let past = caller.piece(&id, at).await;
    assert_eq!(past, Err(NoPiece::Refused(Why::CrossingClosed)));
    assert!(matches!(caller.see(&house.key).await, Ok(Answer::Seen(_))));
}

#[tokio::test]
async fn a_piece_nobody_expects_or_too_big_closes_the_line_and_keeps_nothing() {
    let id = CrossingId::new(&"a".repeat(32)).unwrap();
    for (is_closed, length) in [(true, 10), (false, PIECE + 1)] {
        let house = House::new().await;
        house.work.is_closed.store(is_closed, Ordering::Relaxed);
        let endpoint = house.door(house.mac.clone()).await;
        let caller = house.call(&endpoint).await.unwrap();
        let told = caller.give_piece(&id, 0, &vec![1; length]).await;
        assert!(matches!(told, Err(NoPiece::Line(_))), "{told:?}");
        assert!(house.work.kept.lock().unwrap().is_empty());
    }
}

mod far;
mod meeting;
mod relay;
mod road;
mod trust;
#[cfg(unix)]
mod ways;
