use std::time::Duration;

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::{Desk, Given, Line, Moment, NONCE_LIFE, NONCES_PER_PEER, Refusal};
use crate::confirm::Role;
use crate::net::Asked;
use crate::order::{
    Action, Base64Bytes, MAX_ORDER_BYTES, Nonce, Order, is_order_text, signed_text,
};
use crate::peers::{MachineId, OrderKey, Peer, Peers};

mod confirming;

const HOST: MachineId = MachineId::new([1; 32]);
const OTHER_HOST: MachineId = MachineId::new([2; 32]);
const MAC: MachineId = MachineId::new([0xab; 32]);
const STRANGER: MachineId = MachineId::new([0xcd; 32]);

const fn line(peer: MachineId) -> Line {
    Line { peer, number: 1 }
}

struct Signer(EcdsaKeyPair);

impl Signer {
    fn new() -> Self {
        Self(EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING).unwrap())
    }

    fn key(&self) -> OrderKey {
        OrderKey::new(self.0.public_key().as_ref().try_into().unwrap()).unwrap()
    }

    fn alone(&self) -> Peer {
        Peer {
            orders: Some(self.key()),
            confirms: None,
        }
    }

    fn order(&self, from: MachineId, to: MachineId, nonce: Nonce) -> Order {
        let text = signed_text(from, to, Action::See, "", &nonce);
        let signature = self.0.sign(&SystemRandom::new(), text.as_bytes()).unwrap();
        Order {
            to,
            action: Action::See,
            data: String::new(),
            nonce,
            signature: Base64Bytes(signature.as_ref().try_into().unwrap()),
            confirmation: None,
        }
    }
}

fn read_order(bytes: &[u8]) -> Option<Order> {
    match Asked::read(bytes) {
        Some(Asked::Order(order)) => Some(order),
        _ => None,
    }
}

fn desk(here: MachineId, mac: &Signer) -> Desk {
    let mut peers = Peers::default();
    peers.add(MAC, mac.alone());
    Desk::new(here, Role::Controls, peers)
}

#[test]
fn a_signed_order_from_a_peer_is_taken_once_and_its_repeat_is_refused() {
    let (mac, now) = (Signer::new(), Moment::now());
    let mut desk = desk(HOST, &mac);
    let order = mac.order(MAC, HOST, desk.nonce_for(line(MAC), now).unwrap());
    assert_eq!(desk.accept(line(MAC), &order, now), Ok(Action::See));
    assert_eq!(
        desk.accept(line(MAC), &order, now),
        Err(Refusal::NonceNotOurs)
    );
}

#[test]
fn a_machine_outside_the_list_gets_no_nonce_and_no_answer() {
    let (mac, now) = (Signer::new(), Moment::now());
    let mut desk = desk(HOST, &mac);
    assert_eq!(desk.nonce_for(line(STRANGER), now), Err(Refusal::NotAPeer));
    let nonce = desk.nonce_for(line(MAC), now).unwrap();
    let order = mac.order(STRANGER, HOST, nonce);
    assert_eq!(
        desk.accept(line(STRANGER), &order, now),
        Err(Refusal::NotAPeer)
    );
}

fn later(from: Moment, awake: Duration, wall: Duration) -> Moment {
    Moment {
        awake: from.awake + awake,
        wall: from.wall + wall,
    }
}

#[test]
fn an_order_is_refused_from_the_moment_its_nonce_expires() {
    let (mac, now) = (Signer::new(), Moment::now());
    let mut desk = desk(HOST, &mac);
    let last = mac.order(MAC, HOST, desk.nonce_for(line(MAC), now).unwrap());
    let late = mac.order(MAC, HOST, desk.nonce_for(line(MAC), now).unwrap());
    let almost = NONCE_LIFE - Duration::from_millis(1);
    let before = later(now, almost, almost);
    let end = later(now, NONCE_LIFE, NONCE_LIFE);
    assert_eq!(desk.accept(line(MAC), &last, before), Ok(Action::See));
    assert_eq!(desk.accept(line(MAC), &late, end), Err(Refusal::Expired));
    assert_eq!(
        desk.accept(line(MAC), &late, now),
        Err(Refusal::NonceNotOurs)
    );
}

#[test]
fn a_nonce_expires_while_the_computer_sleeps_or_if_its_clock_goes_back() {
    let (mac, now) = (Signer::new(), Moment::now());
    let mut desk = desk(HOST, &mac);
    let second = Duration::from_secs(1);
    let slept = later(now, second, Duration::from_secs(3600));
    let set_back = Moment {
        awake: now.awake + second,
        wall: now.wall - second,
    };
    let clock_held = later(now, NONCE_LIFE, second);
    for when in [slept, set_back, clock_held] {
        let order = mac.order(MAC, HOST, desk.nonce_for(line(MAC), now).unwrap());
        assert_eq!(desk.accept(line(MAC), &order, when), Err(Refusal::Expired));
    }
}

#[test]
fn an_order_for_another_computer_is_refused_even_with_the_address_rewritten() {
    let (mac, now) = (Signer::new(), Moment::now());
    let mut desk = desk(HOST, &mac);
    let order = mac.order(MAC, OTHER_HOST, desk.nonce_for(line(MAC), now).unwrap());
    assert_eq!(
        desk.accept(line(MAC), &order, now),
        Err(Refusal::OtherComputer)
    );
    let mut rewritten = mac.order(MAC, OTHER_HOST, desk.nonce_for(line(MAC), now).unwrap());
    rewritten.to = HOST;
    assert_eq!(
        desk.accept(line(MAC), &rewritten, now),
        Err(Refusal::BadSignature)
    );
}

#[test]
fn an_order_signed_before_a_restart_never_counts_after_it() {
    let (mac, now) = (Signer::new(), Moment::now());
    let mut before = desk(HOST, &mac);
    let order = mac.order(MAC, HOST, before.nonce_for(line(MAC), now).unwrap());
    drop(before);
    let mut after = desk(HOST, &mac);
    let fresh = after.nonce_for(line(MAC), now).unwrap();
    assert_ne!(fresh, order.nonce);
    assert_eq!(
        after.accept(line(MAC), &order, now),
        Err(Refusal::NonceNotOurs)
    );
}

#[test]
fn a_copied_identity_without_the_order_key_commands_nothing() {
    let (mac, thief, now) = (Signer::new(), Signer::new(), Moment::now());
    let mut desk = desk(HOST, &mac);
    let forged = thief.order(MAC, HOST, desk.nonce_for(line(MAC), now).unwrap());
    assert_eq!(
        desk.accept(line(MAC), &forged, now),
        Err(Refusal::BadSignature)
    );
    let mut flipped = mac.order(MAC, HOST, desk.nonce_for(line(MAC), now).unwrap());
    flipped.signature.0[40] ^= 1;
    assert_eq!(
        desk.accept(line(MAC), &flipped, now),
        Err(Refusal::BadSignature)
    );
}

#[test]
fn one_peer_cannot_use_the_nonce_or_the_signature_of_another() {
    let (mac, second, now) = (Signer::new(), Signer::new(), Moment::now());
    let mut peers = Peers::default();
    peers.add(MAC, mac.alone());
    peers.add(STRANGER, second.alone());
    let mut desk = Desk::new(HOST, Role::Controls, peers);
    let nonce = desk.nonce_for(line(MAC), now).unwrap();
    let stolen = second.order(STRANGER, HOST, nonce);
    assert_eq!(
        desk.accept(line(STRANGER), &stolen, now),
        Err(Refusal::NonceNotOurs)
    );
    assert_eq!(
        desk.accept(line(MAC), &mac.order(MAC, HOST, nonce), now),
        Ok(Action::See)
    );
}

#[test]
fn a_nonce_belongs_to_one_line_and_dies_with_it() {
    let (mac, now) = (Signer::new(), Moment::now());
    let mut desk = desk(HOST, &mac);
    let again = Line {
        peer: MAC,
        number: 2,
    };
    let order = mac.order(MAC, HOST, desk.nonce_for(line(MAC), now).unwrap());
    assert_eq!(desk.accept(again, &order, now), Err(Refusal::NonceNotOurs));
    desk.hang_up(line(MAC));
    assert_eq!(
        desk.accept(line(MAC), &order, now),
        Err(Refusal::NonceNotOurs)
    );
}

#[test]
fn a_forgotten_peer_loses_the_nonce_it_already_had() {
    let (mac, now) = (Signer::new(), Moment::now());
    let mut desk = desk(HOST, &mac);
    let order = mac.order(MAC, HOST, desk.nonce_for(line(MAC), now).unwrap());
    desk.forget(MAC);
    assert_eq!(desk.accept(line(MAC), &order, now), Err(Refusal::NotAPeer));
}

#[test]
fn a_peer_holds_few_nonces_and_the_oldest_goes_first() {
    let (mac, now) = (Signer::new(), Moment::now());
    let mut desk = desk(HOST, &mac);
    let nonces: Vec<_> = (0..=NONCES_PER_PEER)
        .map(|_| desk.nonce_for(line(MAC), now).unwrap())
        .collect();
    assert_eq!(desk.given.len(), NONCES_PER_PEER);
    let first = mac.order(MAC, HOST, nonces[0]);
    let second = mac.order(MAC, HOST, nonces[1]);
    assert_eq!(
        desk.accept(line(MAC), &first, now),
        Err(Refusal::NonceNotOurs)
    );
    assert_eq!(desk.accept(line(MAC), &second, now), Ok(Action::See));
}

#[test]
fn the_signed_text_never_changes_by_accident() {
    assert_eq!(
        signed_text(MAC, HOST, Action::See, "", &Base64Bytes([7; 32])),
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
        data: String::new(),
        nonce: Base64Bytes([7; 32]),
        signature: Base64Bytes(next().try_into().unwrap()),
        confirmation: None,
    };
    assert!(order.is_signed_by(MAC, &key));
    assert!(!order.is_signed_by(STRANGER, &key));
    order.nonce = Base64Bytes([8; 32]);
    assert!(!order.is_signed_by(MAC, &key));
}

#[test]
fn a_signature_made_by_the_secure_enclave_is_understood() {
    let mut lines = include_str!("enclave-see.txt").lines();
    let mut next = || STANDARD.decode(lines.next().unwrap()).unwrap();
    let key = OrderKey::new(next().try_into().unwrap()).unwrap();
    let order = Order {
        to: HOST,
        action: Action::See,
        data: String::new(),
        nonce: Base64Bytes([7; 32]),
        signature: Base64Bytes(next().try_into().unwrap()),
        confirmation: None,
    };
    assert!(order.is_signed_by(MAC, &key));
    assert!(!order.is_signed_by(STRANGER, &key));
}

#[test]
fn only_an_order_text_is_ever_signed_by_a_chip() {
    let text = signed_text(MAC, HOST, Action::See, "", &Base64Bytes([7; 32]));
    assert!(is_order_text(&text));
    assert!(is_order_text("kiwibridge-host-forget-v1\nfrom:a\n"));
    assert!(is_order_text("kiwibridge-host-list-v1\nfrom:a\n"));
    assert!(!is_order_text("kiwibridge-host-join-v1\nfrom:a\n"));
    for other in [
        "",
        "see",
        "kiwibridge-host-order-v2\n",
        "kiwibridge-host-order-v1",
    ] {
        assert!(!is_order_text(other), "{other}");
    }
    assert!(!is_order_text(&format!(
        "{text}{}",
        "a".repeat(MAX_ORDER_BYTES)
    )));
}

#[test]
fn an_order_crosses_as_json_and_anything_odd_is_not_read() {
    let mac = Signer::new();
    let order = mac.order(MAC, HOST, Base64Bytes([7; 32]));
    let json = serde_json::to_string(&Asked::Order(order.clone())).unwrap();
    assert_eq!(read_order(json.as_bytes()), Some(order));
    let odd = [
        json.replace("\"see\"", "\"shell\""),
        json.replacen("\"to\"", "\"folder\":\"/\",\"to\"", 1),
        json.replace("0101", "01"),
        json.replace("Bwc", "Bw"),
        format!("{json}{}", " ".repeat(MAX_ORDER_BYTES)),
    ];
    for text in odd {
        assert_ne!(text, json);
        assert_eq!(read_order(text.as_bytes()), None, "{text}");
    }
}

#[test]
fn a_key_that_is_not_an_uncompressed_point_of_the_curve_is_no_order_key() {
    let good: [u8; 65] = Signer::new().key().bytes().try_into().unwrap();
    assert!(OrderKey::new(good).is_some());
    let mut compressed = good;
    compressed[0] = 2;
    let mut off_the_curve = good;
    off_the_curve[64] ^= 1;
    assert_eq!(OrderKey::new(compressed), None);
    assert_eq!(OrderKey::new(off_the_curve), None);
}
