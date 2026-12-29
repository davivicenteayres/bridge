use std::sync::Arc;

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use iroh::endpoint::Connection;
use iroh::{Endpoint, EndpointAddr, RelayUrl, SecretKey, TransportAddr};
use rustls::crypto::{CryptoProvider, aws_lc_rs as tls};

use super::{
    ALPN, Answer, CallError, Caller, FORGOTTEN, Guests, Host, NOT_AN_ORDER, OrderSigner, Tally,
    UNKNOWN_MACHINE, WEAK_GROUP, group_of, machine_of, secured,
};
use crate::desk::Desk;
use crate::order::{Action, Base64Bytes, Nonce, Order, signed_text};
use crate::peers::{MachineId, OrderKey, Peers};

struct TestKey(EcdsaKeyPair);

impl TestKey {
    fn new() -> Self {
        Self(EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING).unwrap())
    }
}

impl OrderSigner for TestKey {
    fn sign(&self, text: &str) -> Option<[u8; 64]> {
        let signature = self.0.sign(&SystemRandom::new(), text.as_bytes()).ok()?;
        signature.as_ref().try_into().ok()
    }
}

fn id_of(identity: &SecretKey) -> MachineId {
    MachineId::new(*identity.public().as_bytes())
}

async fn at_home(builder: iroh::endpoint::Builder) -> Endpoint {
    builder
        .clear_ip_transports()
        .bind_addr("127.0.0.1:0")
        .unwrap()
        .bind()
        .await
        .unwrap()
}

struct House {
    host: Arc<Host>,
    address: EndpointAddr,
    there: MachineId,
    mac: SecretKey,
    key: TestKey,
}

impl House {
    async fn new() -> Self {
        let (mac, key) = (SecretKey::generate(), TestKey::new());
        let mut peers = Peers::default();
        let point = key.0.public_key().as_ref().try_into().unwrap();
        peers.add(id_of(&mac), OrderKey::new(point).unwrap());
        let identity = SecretKey::generate();
        let there = id_of(&identity);
        let host = Host::new(Desk::new(there, peers), Box::new(|_: &str| {}));
        let endpoint = at_home(secured(identity, &[], host.guests())).await;
        let address = EndpointAddr::from_parts(
            endpoint.id(),
            endpoint.bound_sockets().into_iter().map(TransportAddr::Ip),
        );
        tokio::spawn(Arc::clone(&host).serve(endpoint));
        Self {
            host,
            address,
            there,
            mac,
            key,
        }
    }

    async fn door(&self, identity: SecretKey) -> Endpoint {
        at_home(secured(identity, &[], Guests::new([self.there]))).await
    }

    async fn call(&self, endpoint: &Endpoint) -> Result<Caller, CallError> {
        Caller::dial(endpoint, self.address.clone(), &[]).await
    }

    fn order(&self, to: MachineId, nonce: Nonce) -> Order {
        let text = signed_text(id_of(&self.mac), to, Action::See, &nonce);
        Order {
            to,
            action: Action::See,
            nonce,
            signature: Base64Bytes(self.key.sign(&text).unwrap()),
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
    let mut caller = house.call(&endpoint).await.unwrap();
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
    let mut caller = house.call(&endpoint).await.unwrap();
    let first = house.order(house.there, caller.nonce());
    assert!(matches!(caller.send(&first).await, Ok(Answer::Seen(_))));
    assert_eq!(caller.send(&first).await, Ok(Answer::Refused));
    assert_eq!(caller.see(&TestKey::new()).await, Ok(Answer::Refused));
    let elsewhere = house.order(MachineId::new([9; 32]), caller.nonce());
    assert_eq!(caller.send(&elsewhere).await, Ok(Answer::Refused));
    assert!(matches!(caller.see(&house.key).await, Ok(Answer::Seen(_))));
}

#[tokio::test]
async fn an_order_kept_from_a_line_is_refused_on_the_next_one() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let before = house.call(&endpoint).await.unwrap();
    let kept = house.order(house.there, before.nonce());
    before.connection().close(0u32.into(), b"");
    let mut after = house.call(&endpoint).await.unwrap();
    assert_eq!(group_of(after.connection()), Some(super::GROUP));
    assert_eq!(after.send(&kept).await, Ok(Answer::Refused));
}

#[tokio::test]
async fn forgetting_a_machine_drops_its_line_and_keeps_it_out() {
    let house = House::new().await;
    let endpoint = house.door(house.mac.clone()).await;
    let mut caller = house.call(&endpoint).await.unwrap();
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
    assert!(
        matches!(&refused, Some(CallError::Unreachable(why)) if why.contains("andshake")),
        "{refused:?}"
    );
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
        matches!(&refused, Some(CallError::Unreachable(why)) if why.contains("rejected locally")),
        "{refused:?}"
    );
    assert!(listening.await.unwrap().is_some());
}

#[tokio::test]
async fn a_host_cuts_a_weak_group_with_its_own_code() {
    let (mac, there) = (SecretKey::generate(), SecretKey::generate());
    let host = Host::new(
        Desk::new(id_of(&there), Peers::default()),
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
    let TransportAddr::Ip(door) = house.address.addrs.first().unwrap() else {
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
    let mut seen = Tally::default();
    for _ in 0..100 {
        let more = house.host.guests().take_missed();
        seen.strangers += more.strangers;
        seen.unproven += more.unproven;
        if seen.unproven > 0 && seen.strangers > 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(seen.strangers, 1);
    assert!(seen.unproven > 0, "{seen:?}");
    let line = seen.line().unwrap();
    assert!(line.contains("1 de computador fora da lista"), "{line}");
    assert!(!line.contains("127.0.0.1"));
    assert_eq!(Tally::default().line(), None);
}
