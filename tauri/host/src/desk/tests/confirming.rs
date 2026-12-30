use aws_lc_rs::encoding::{AsDer, PublicKeyX509Der};
use aws_lc_rs::rsa::KeySize;
use aws_lc_rs::signature::{RSA_PKCS1_SHA256, RsaKeyPair};

use super::*;
use crate::confirm::{Allows, ConfirmKey, Confirmation, Pass, confirm_text, pass_text};
use crate::desk::{CONFIRMED_LIFE, PASS_LIFE};

const CONFIRMED: [Action; 3] = [Action::Open, Action::Message, Action::Move];

struct Mac {
    orders: Signer,
    finger: Signer,
}

impl Signer {
    fn sign(&self, text: &str) -> [u8; 64] {
        let signature = self.0.sign(&SystemRandom::new(), text.as_bytes()).unwrap();
        signature.as_ref().try_into().unwrap()
    }
}

impl Mac {
    fn new() -> Self {
        Self {
            orders: Signer::new(),
            finger: Signer::new(),
        }
    }

    fn peer(&self) -> Peer {
        Peer {
            orders: Some(self.orders.key()),
            confirms: Some(ConfirmKey::Enclave(self.finger.key())),
        }
    }

    fn desk(&self, role: Role) -> Desk {
        let mut peers = Peers::default();
        peers.add(MAC, self.peer());
        Desk::new(HOST, role, peers)
    }

    fn order(&self, action: Action, data: &str, nonce: Nonce) -> Order {
        let text = signed_text(MAC, HOST, action, data, &nonce);
        Order {
            to: HOST,
            action,
            data: data.to_owned(),
            nonce,
            signature: Base64Bytes(self.orders.sign(&text)),
            confirmation: None,
        }
    }

    fn confirmed(&self, action: Action, data: &str, nonce: Nonce) -> Order {
        let text = confirm_text(MAC, HOST, action, data, &nonce);
        Order {
            confirmation: Some(Confirmation(self.finger.sign(&text).to_vec())),
            ..self.order(action, data, nonce)
        }
    }

    fn pass(&self, allows: Allows, nonce: Nonce) -> Pass {
        let text = pass_text(MAC, HOST, allows, &nonce);
        Pass {
            to: HOST,
            allows,
            nonce,
            signature: Confirmation(self.finger.sign(&text).to_vec()),
        }
    }
}

fn number(desk: &mut Desk, now: Moment) -> Nonce {
    desk.nonce_for(line(MAC), now).unwrap()
}

fn passed(mac: &Mac, desk: &mut Desk, allows: Allows, now: Moment) -> Result<(), Refusal> {
    let nonce = number(desk, now);
    desk.take_pass(line(MAC), &mac.pass(allows, nonce), now)
}

fn does(mac: &Mac, desk: &mut Desk, action: Action, now: Moment) -> Result<Action, Refusal> {
    let nonce = number(desk, now);
    desk.accept(line(MAC), &mac.order(action, "", nonce), now)
}

#[test]
fn a_computer_that_controls_asks_for_the_person_every_time() {
    let (mac, now) = (Mac::new(), Moment::now());
    let mut desk = mac.desk(Role::Controls);
    passed(&mac, &mut desk, Allows::LookAndStop, now).unwrap();
    for action in CONFIRMED {
        assert_eq!(
            does(&mac, &mut desk, action, now),
            Err(Refusal::NeedsConfirmation)
        );
        let nonce = number(&mut desk, now);
        let order = mac.confirmed(action, "x", nonce);
        assert_eq!(desk.accept(line(MAC), &order, now), Ok(action));
        assert_eq!(
            desk.accept(line(MAC), &order, now),
            Err(Refusal::NonceNotOurs)
        );
    }
}

#[test]
fn a_confirmation_covers_the_action_the_data_and_nothing_else() {
    let (mac, now) = (Mac::new(), Moment::now());
    let mut desk = mac.desk(Role::Controls);
    let nonce = number(&mut desk, now);
    let agreed = mac
        .confirmed(Action::Message, "bom dia", nonce)
        .confirmation;
    for (action, data) in [(Action::Message, "apaga tudo"), (Action::Open, "bom dia")] {
        let nonce = number(&mut desk, now);
        let order = Order {
            confirmation: agreed.clone(),
            ..mac.order(action, data, nonce)
        };
        assert_eq!(
            desk.accept(line(MAC), &order, now),
            Err(Refusal::BadConfirmation)
        );
    }
    let nonce = number(&mut desk, now);
    let mut order = mac.confirmed(Action::Message, "bom dia", nonce);
    order.data = "apaga tudo".to_owned();
    assert_eq!(
        desk.accept(line(MAC), &order, now),
        Err(Refusal::BadSignature)
    );
}

#[test]
fn no_signature_serves_in_the_place_of_another() {
    let (mac, now) = (Mac::new(), Moment::now());
    let mut desk = mac.desk(Role::Controls);
    let nonce = number(&mut desk, now);
    let order = mac.order(Action::Open, "", nonce);
    for signature in [
        order.signature.0,
        mac.finger
            .sign(&signed_text(MAC, HOST, Action::Open, "", &nonce)),
        mac.finger
            .sign(&pass_text(MAC, HOST, Allows::Everything, &nonce)),
    ] {
        let nonce_again = Given {
            nonce,
            to: line(MAC),
            at: now,
        };
        desk.given.clear();
        desk.given.push_back(nonce_again);
        let order = Order {
            confirmation: Some(Confirmation(signature.to_vec())),
            ..order.clone()
        };
        assert_eq!(
            desk.accept(line(MAC), &order, now),
            Err(Refusal::BadConfirmation)
        );
    }
    let nonce = number(&mut desk, now);
    let mut pass = mac.pass(Allows::LookAndStop, nonce);
    let text = pass_text(MAC, HOST, Allows::LookAndStop, &nonce);
    pass.signature = Confirmation(mac.orders.sign(&text).to_vec());
    assert_eq!(
        desk.take_pass(line(MAC), &pass, now),
        Err(Refusal::BadConfirmation)
    );
}

#[test]
fn the_person_has_three_minutes_and_an_order_alone_has_one() {
    let (mac, now) = (Mac::new(), Moment::now());
    let mut desk = mac.desk(Role::Controls);
    let second = Duration::from_secs(1);
    for (waited, expected) in [
        (CONFIRMED_LIFE - second, Ok(Action::Open)),
        (CONFIRMED_LIFE, Err(Refusal::Expired)),
    ] {
        let order = mac.confirmed(Action::Open, "", number(&mut desk, now));
        assert_eq!(
            desk.accept(line(MAC), &order, later(now, waited, waited)),
            expected
        );
    }
    let order = mac.order(Action::See, "", number(&mut desk, now));
    let late = later(now, NONCE_LIFE, NONCE_LIFE);
    assert_eq!(desk.accept(line(MAC), &order, late), Err(Refusal::Expired));
}

#[test]
fn the_pass_of_the_day_opens_what_the_role_of_this_computer_says() {
    let (mac, now) = (Mac::new(), Moment::now());
    let mut controls = mac.desk(Role::Controls);
    let mut receives = mac.desk(Role::Receives);
    assert_eq!(does(&mac, &mut receives, Action::See, now), Ok(Action::See));
    assert_eq!(
        does(&mac, &mut receives, Action::Agents, now),
        Err(Refusal::NeedsPass)
    );
    assert_eq!(
        passed(&mac, &mut controls, Allows::Everything, now),
        Err(Refusal::WrongPass)
    );
    assert_eq!(
        passed(&mac, &mut receives, Allows::LookAndStop, now),
        Err(Refusal::WrongPass)
    );
    passed(&mac, &mut controls, Allows::LookAndStop, now).unwrap();
    passed(&mac, &mut receives, Allows::Everything, now).unwrap();
    for action in [Action::Agents, Action::Stop] {
        assert_eq!(does(&mac, &mut controls, action, now), Ok(action));
        assert_eq!(does(&mac, &mut receives, action, now), Ok(action));
    }
    for action in CONFIRMED {
        assert_eq!(does(&mac, &mut receives, action, now), Ok(action));
    }
}

#[test]
fn the_pass_lasts_a_day_counting_the_sleep_of_the_computer() {
    let (mac, now) = (Mac::new(), Moment::now());
    let mut desk = mac.desk(Role::Receives);
    passed(&mac, &mut desk, Allows::Everything, now).unwrap();
    let minute = Duration::from_mins(1);
    let almost = later(now, PASS_LIFE - minute, PASS_LIFE - minute);
    assert_eq!(
        does(&mac, &mut desk, Action::Stop, almost),
        Ok(Action::Stop)
    );
    let slept = later(now, minute, PASS_LIFE);
    assert_eq!(
        does(&mac, &mut desk, Action::Stop, slept),
        Err(Refusal::NeedsPass)
    );
}

#[test]
fn the_pass_falls_with_the_peer_its_keys_or_the_role() {
    let (mac, now) = (Mac::new(), Moment::now());
    let changes: [fn(&mut Desk, &Mac); 3] = [
        |desk, mac| {
            desk.forget(MAC);
            desk.change_peer(MAC, mac.peer());
        },
        |desk, mac| desk.change_peer(MAC, mac.peer()),
        |desk, _| {
            desk.set_role(Role::Controls);
            desk.set_role(Role::Receives);
        },
    ];
    for change in changes {
        let mut desk = mac.desk(Role::Receives);
        passed(&mac, &mut desk, Allows::Everything, now).unwrap();
        change(&mut desk, &mac);
        assert_eq!(
            does(&mac, &mut desk, Action::Agents, now),
            Err(Refusal::NeedsPass)
        );
    }
}

#[test]
fn a_peer_without_a_key_of_confirmation_only_sees() {
    let (mac, now) = (Mac::new(), Moment::now());
    let mut peers = Peers::default();
    peers.add(MAC, mac.orders.alone());
    let mut desk = Desk::new(HOST, Role::Controls, peers);
    assert_eq!(does(&mac, &mut desk, Action::See, now), Ok(Action::See));
    let order = mac.confirmed(Action::Open, "", number(&mut desk, now));
    assert_eq!(
        desk.accept(line(MAC), &order, now),
        Err(Refusal::NeedsConfirmation)
    );
    assert_eq!(
        passed(&mac, &mut desk, Allows::LookAndStop, now),
        Err(Refusal::BadConfirmation)
    );
}

#[test]
fn the_key_of_windows_hello_confirms_too() {
    let (mac, now) = (Mac::new(), Moment::now());
    let hello = RsaKeyPair::generate(KeySize::Rsa2048).unwrap();
    let spki: PublicKeyX509Der<'_> = hello.public_key().as_der().unwrap();
    let confirms = ConfirmKey::hello(spki.as_ref().to_vec());
    assert!(confirms.is_some());
    assert_eq!(ConfirmKey::hello(vec![7; 64]), None);
    let mut desk = mac.desk(Role::Controls);
    let orders = Some(mac.orders.key());
    desk.change_peer(MAC, Peer { orders, confirms });
    let nonce = number(&mut desk, now);
    let text = confirm_text(MAC, HOST, Action::Open, "", &nonce);
    let mut signature = vec![0; hello.public_modulus_len()];
    hello
        .sign(
            &RSA_PKCS1_SHA256,
            &SystemRandom::new(),
            text.as_bytes(),
            &mut signature,
        )
        .unwrap();
    let order = Order {
        confirmation: Some(Confirmation(signature)),
        ..mac.order(Action::Open, "", nonce)
    };
    assert_eq!(desk.accept(line(MAC), &order, now), Ok(Action::Open));
}

#[test]
fn a_computer_that_only_receives_never_orders_anything() {
    let (mac, now) = (Mac::new(), Moment::now());
    let mut desk = mac.desk(Role::Receives);
    let order = mac.order(Action::See, "", number(&mut desk, now));
    let again = number(&mut desk, now);
    let given = std::mem::take(&mut desk.given);
    let orders = None;
    let confirms = mac.peer().confirms;
    desk.change_peer(MAC, Peer { orders, confirms });
    assert_eq!(
        desk.nonce_for(line(MAC), now).err(),
        Some(Refusal::NeverOrders)
    );
    desk.given = given;
    assert_eq!(
        desk.accept(line(MAC), &order, now),
        Err(Refusal::NeverOrders)
    );
    assert_eq!(
        desk.take_pass(line(MAC), &mac.pass(Allows::Everything, again), now),
        Err(Refusal::NeverOrders)
    );
}
