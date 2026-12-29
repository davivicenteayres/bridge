use std::time::{Duration, Instant};

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::{Desk, NONCE_LIFE, NONCES_PER_PEER, Refusal};
use crate::order::{Action, Base64Bytes, MAX_ORDER_BYTES, Nonce, Order, signed_text};
use crate::peers::{MachineId, OrderKey, Peers};

const HOST: MachineId = MachineId::new([1; 32]);
const OTHER_HOST: MachineId = MachineId::new([2; 32]);
const MAC: MachineId = MachineId::new([0xab; 32]);
const STRANGER: MachineId = MachineId::new([0xcd; 32]);

struct Signer(EcdsaKeyPair);

impl Signer {
    fn new() -> Self {
        Self(EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING).unwrap())
    }

    fn key(&self) -> OrderKey {
        OrderKey::new(self.0.public_key().as_ref().try_into().unwrap()).unwrap()
    }

    fn order(&self, from: MachineId, to: MachineId, nonce: Nonce) -> Order {
        let text = signed_text(from, to, Action::See, &nonce);
        let signature = self.0.sign(&SystemRandom::new(), text.as_bytes()).unwrap();
        Order {
            to,
            action: Action::See,
            nonce,
            signature: Base64Bytes(signature.as_ref().try_into().unwrap()),
        }
    }
}

fn desk(here: MachineId, mac: &Signer) -> Desk {
    let mut peers = Peers::default();
    peers.add(MAC, mac.key());
    Desk::new(here, peers)
}

#[test]
fn a_signed_order_from_a_peer_is_taken_once_and_its_repeat_is_refused() {
    let (mac, now) = (Signer::new(), Instant::now());
    let mut desk = desk(HOST, &mac);
    let order = mac.order(MAC, HOST, desk.nonce_for(MAC, now).unwrap());
    assert_eq!(desk.accept(MAC, &order, now), Ok(Action::See));
    assert_eq!(desk.accept(MAC, &order, now), Err(Refusal::NonceNotOurs));
}

#[test]
fn a_machine_outside_the_list_gets_no_nonce_and_no_answer() {
    let (mac, now) = (Signer::new(), Instant::now());
    let mut desk = desk(HOST, &mac);
    assert_eq!(desk.nonce_for(STRANGER, now), Err(Refusal::NotAPeer));
    let nonce = desk.nonce_for(MAC, now).unwrap();
    let order = mac.order(STRANGER, HOST, nonce);
    assert_eq!(desk.accept(STRANGER, &order, now), Err(Refusal::NotAPeer));
}

#[test]
fn an_order_is_refused_from_the_moment_its_nonce_expires() {
    let (mac, now) = (Signer::new(), Instant::now());
    let mut desk = desk(HOST, &mac);
    let last = mac.order(MAC, HOST, desk.nonce_for(MAC, now).unwrap());
    let late = mac.order(MAC, HOST, desk.nonce_for(MAC, now).unwrap());
    let end = now + NONCE_LIFE;
    let before = end - Duration::from_millis(1);
    assert_eq!(desk.accept(MAC, &last, before), Ok(Action::See));
    assert_eq!(desk.accept(MAC, &late, end), Err(Refusal::Expired));
    assert_eq!(desk.accept(MAC, &late, now), Err(Refusal::NonceNotOurs));
}

#[test]
fn an_order_for_another_computer_is_refused_even_with_the_address_rewritten() {
    let (mac, now) = (Signer::new(), Instant::now());
    let mut desk = desk(HOST, &mac);
    let order = mac.order(MAC, OTHER_HOST, desk.nonce_for(MAC, now).unwrap());
    assert_eq!(desk.accept(MAC, &order, now), Err(Refusal::OtherComputer));
    let mut rewritten = mac.order(MAC, OTHER_HOST, desk.nonce_for(MAC, now).unwrap());
    rewritten.to = HOST;
    assert_eq!(
        desk.accept(MAC, &rewritten, now),
        Err(Refusal::BadSignature)
    );
}

#[test]
fn an_order_signed_before_a_restart_never_counts_after_it() {
    let (mac, now) = (Signer::new(), Instant::now());
    let mut before = desk(HOST, &mac);
    let order = mac.order(MAC, HOST, before.nonce_for(MAC, now).unwrap());
    drop(before);
    let mut after = desk(HOST, &mac);
    let fresh = after.nonce_for(MAC, now).unwrap();
    assert_ne!(fresh, order.nonce);
    assert_eq!(after.accept(MAC, &order, now), Err(Refusal::NonceNotOurs));
}

#[test]
fn a_copied_identity_without_the_order_key_commands_nothing() {
    let (mac, thief, now) = (Signer::new(), Signer::new(), Instant::now());
    let mut desk = desk(HOST, &mac);
    let forged = thief.order(MAC, HOST, desk.nonce_for(MAC, now).unwrap());
    assert_eq!(desk.accept(MAC, &forged, now), Err(Refusal::BadSignature));
    let mut flipped = mac.order(MAC, HOST, desk.nonce_for(MAC, now).unwrap());
    flipped.signature.0[40] ^= 1;
    assert_eq!(desk.accept(MAC, &flipped, now), Err(Refusal::BadSignature));
}

#[test]
fn one_peer_cannot_use_the_nonce_or_the_signature_of_another() {
    let (mac, second, now) = (Signer::new(), Signer::new(), Instant::now());
    let mut peers = Peers::default();
    peers.add(MAC, mac.key());
    peers.add(STRANGER, second.key());
    let mut desk = Desk::new(HOST, peers);
    let nonce = desk.nonce_for(MAC, now).unwrap();
    let stolen = second.order(STRANGER, HOST, nonce);
    assert_eq!(
        desk.accept(STRANGER, &stolen, now),
        Err(Refusal::NonceNotOurs)
    );
    assert_eq!(
        desk.accept(MAC, &mac.order(MAC, HOST, nonce), now),
        Ok(Action::See)
    );
}

#[test]
fn a_forgotten_peer_loses_the_nonce_it_already_had() {
    let (mac, now) = (Signer::new(), Instant::now());
    let mut desk = desk(HOST, &mac);
    let order = mac.order(MAC, HOST, desk.nonce_for(MAC, now).unwrap());
    desk.forget(MAC);
    assert_eq!(desk.accept(MAC, &order, now), Err(Refusal::NotAPeer));
}

#[test]
fn a_peer_holds_few_nonces_and_the_oldest_goes_first() {
    let (mac, now) = (Signer::new(), Instant::now());
    let mut desk = desk(HOST, &mac);
    let nonces: Vec<_> = (0..=NONCES_PER_PEER)
        .map(|_| desk.nonce_for(MAC, now).unwrap())
        .collect();
    assert_eq!(desk.given.len(), NONCES_PER_PEER);
    let first = mac.order(MAC, HOST, nonces[0]);
    let second = mac.order(MAC, HOST, nonces[1]);
    assert_eq!(desk.accept(MAC, &first, now), Err(Refusal::NonceNotOurs));
    assert_eq!(desk.accept(MAC, &second, now), Ok(Action::See));
}

#[test]
fn the_signed_text_never_changes_by_accident() {
    assert_eq!(
        signed_text(MAC, HOST, Action::See, &Base64Bytes([7; 32])),
        include_str!("signed-see.txt")
    );
}

#[test]
fn a_signature_made_by_the_mac_cryptokit_is_understood() {
    let mut lines = include_str!("cryptokit-see.txt").lines();
    let mut next = || STANDARD.decode(lines.next().unwrap()).unwrap();
    let key = OrderKey::new(next().try_into().unwrap()).unwrap();
    let mut order = Order {
        to: HOST,
        action: Action::See,
        nonce: Base64Bytes([7; 32]),
        signature: Base64Bytes(next().try_into().unwrap()),
    };
    assert!(order.is_signed_by(MAC, &key));
    assert!(!order.is_signed_by(STRANGER, &key));
    order.nonce = Base64Bytes([8; 32]);
    assert!(!order.is_signed_by(MAC, &key));
}

#[test]
fn an_order_crosses_as_json_and_anything_odd_is_not_read() {
    let mac = Signer::new();
    let order = mac.order(MAC, HOST, Base64Bytes([7; 32]));
    let json = serde_json::to_string(&order).unwrap();
    assert_eq!(Order::read(json.as_bytes()), Some(order));
    let odd = [
        json.replace("\"see\"", "\"shell\""),
        json.replacen('{', "{\"folder\":\"/\",", 1),
        json.replace("0101", "01"),
        json.replace("Bwc", "Bw"),
        format!("{json}{}", " ".repeat(MAX_ORDER_BYTES)),
    ];
    for text in odd {
        assert_ne!(text, json);
        assert_eq!(Order::read(text.as_bytes()), None, "{text}");
    }
}

#[test]
fn a_key_that_is_not_an_uncompressed_point_is_no_order_key() {
    assert_eq!(OrderKey::new([2; 65]), None);
}
