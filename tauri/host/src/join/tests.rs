use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{
    ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, Ed25519KeyPair, KeyPair,
};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::*;

pub(crate) const SESSION: Session = Session([7; 32]);
pub(crate) const NOW: u64 = 1_000_000;

type Forge = fn(&Computer, &Computer, &str, &str) -> Vec<u8>;

pub(crate) struct Computer {
    pub(crate) identity: Ed25519KeyPair,
    pub(crate) orders: EcdsaKeyPair,
    pub(crate) confirms: EcdsaKeyPair,
    pub(crate) role: Role,
    pub(crate) seed: [u8; 32],
}

pub(crate) fn point(key: &EcdsaKeyPair) -> OrderKey {
    OrderKey::new(key.public_key().as_ref().try_into().unwrap()).unwrap()
}

impl Computer {
    pub(crate) fn new(role: Role) -> Self {
        let mut seed = [0; 32];
        aws_lc_rs::rand::fill(&mut seed).unwrap();
        Self::of(role, &seed)
    }

    pub(crate) fn of(role: Role, seed: &[u8; 32]) -> Self {
        let key = || EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING).unwrap();
        Self {
            identity: Ed25519KeyPair::from_seed_unchecked(seed).unwrap(),
            orders: key(),
            confirms: key(),
            role,
            seed: *seed,
        }
    }

    pub(crate) fn card(&self) -> Card {
        let controls = self.role == Role::Controls;
        Card {
            identity: MachineId::new(self.identity.public_key().as_ref().try_into().unwrap()),
            orders: controls.then(|| point(&self.orders)),
            confirms: controls.then(|| ConfirmKey::Enclave(point(&self.confirms))),
            role: self.role,
        }
    }

    pub(crate) fn sign(&self, text: &str) -> Vec<u8> {
        match self.role {
            Role::Controls => {
                let signed = self.confirms.sign(&SystemRandom::new(), text.as_bytes());
                signed.unwrap().as_ref().to_vec()
            }
            Role::Receives => self.identity.sign(text.as_bytes()).as_ref().to_vec(),
        }
    }
}

fn start(computer: &Computer, side: Side) -> (Committed, Commitment) {
    Committed::start(SESSION, side, computer.card(), Asks::TheTerminal, NOW).unwrap()
}

fn compared(a: &Computer, b: &Computer) -> (Compared, Compared) {
    let (at_a, from_a) = start(a, Side::A);
    let (at_b, from_b) = start(b, Side::B);
    let (at_a, open_a) = at_a.receive(from_b, NOW).unwrap();
    let (at_b, open_b) = at_b.receive(from_a, NOW).unwrap();
    (
        at_a.receive(open_b, NOW).unwrap(),
        at_b.receive(open_a, NOW).unwrap(),
    )
}

pub(crate) fn known_accepting() -> [Accepting; 2] {
    const POINTS: [&str; 3] = [
        "BGsX0fLhLEJH+Lzm5WOkQPJ3A32BLeszoPShOUXYmMKWT+NC4v4af5uO5+tKfA+eFivOM1drMV7Oy7ZAaDe/UfU=",
        "BHzyexiNA09+ilI4AwS1GsPAiWnid/IbNaYLSPxHZpl4B3dVENuO0EApPZrGn3Qw27p9reY86YIpngS3nSJ4c9E=",
        "BF7L5NGmMwpEyPfvlR1L8WXmxrch762phftBZhvG5/1shzRkDEmY/343SwbOGmSi7NgqsDY4T7g9mnmxJ6J9UDI=",
    ];
    let point = |at: usize| {
        let bytes = STANDARD.decode(POINTS[at]).unwrap();
        OrderKey::new(bytes.try_into().unwrap()).unwrap()
    };
    let opening = |identity: u8, orders, confirms, role| Opening {
        card: Card {
            identity: MachineId::new([identity; 32]),
            orders,
            confirms,
            role,
        },
        salt: [identity + 4; 32],
    };
    let ours = || {
        let confirms = Some(ConfirmKey::Enclave(point(1)));
        opening(1, Some(point(0)), confirms, Role::Controls)
    };
    let hello = Some(ConfirmKey::Hello(vec![9; 91]));
    let windows = opening(2, Some(point(2)), hello, Role::Controls);
    let linux = opening(0xab, None, None, Role::Receives);
    [(Side::A, windows), (Side::B, linux)].map(|(side, theirs)| Accepting {
        exchange: Exchange::new(SESSION, side, ours(), theirs).unwrap(),
        since: Clock(NOW),
    })
}

pub(crate) fn known_vouching() -> [Proof; 2] {
    let [_, known] = known_accepting();
    let Exchange { ours, theirs, .. } = known.exchange;
    [Side::A, Side::B].map(|side| {
        let salted = |salt: u8| Proof {
            session: SESSION,
            side,
            ours: theirs.clone(),
            theirs: Opening {
                salt: [salt; 32],
                ..ours.clone()
            },
            signed_here: Vec::new(),
            signed_there: Vec::new(),
        };
        let starts_with_zero = |it: &Proof| it.shown_there().starts_with('0');
        (0..=u8::MAX).map(salted).find(starts_with_zero).unwrap()
    })
}

pub(crate) fn accepting(a: &Computer, b: &Computer) -> (Accepting, Accepting) {
    let (at_a, at_b) = compared(a, b);
    let (shown_a, shown_b) = (at_a.shown_here(), at_b.shown_here());
    (
        at_a.typed(&shown_b, NOW).unwrap(),
        at_b.typed(&shown_a, NOW).unwrap(),
    )
}

#[test]
fn two_computers_join_and_each_keeps_the_keys_of_the_other() {
    for role in [Role::Controls, Role::Receives] {
        let (mac, other) = (Computer::new(Role::Controls), Computer::new(role));
        let (at_mac, at_other) = accepting(&mac, &other);
        let (from_mac, from_other) = (mac.sign(&at_mac.to_sign()), other.sign(&at_other.to_sign()));
        let at_mac = at_mac.signed(from_mac.clone(), NOW).unwrap();
        let at_other = at_other.signed(from_other, NOW).unwrap();
        let kept = at_mac.receive(at_other.signature(), NOW).unwrap();
        assert_eq!((kept.machine(), kept.role()), (other.card().identity, role));
        assert_eq!(kept.peer(), other.card().peer());
        let kept = at_other.receive(&from_mac, NOW).unwrap();
        assert_eq!(kept.machine(), mac.card().identity);
        assert_eq!(kept.peer(), mac.card().peer());
    }
}

#[test]
fn someone_in_the_middle_leaves_two_exchanges_that_never_match() {
    let (mac, windows) = (Computer::new(Role::Controls), Computer::new(Role::Controls));
    let middle = Computer::new(Role::Controls);
    let (at_mac, to_mac) = compared(&mac, &middle);
    let (to_windows, at_windows) = compared(&middle, &windows);
    assert_ne!(at_mac.exchange.transcript, at_windows.exchange.transcript);
    assert_eq!(at_mac.shown_here(), to_windows_number(&to_mac));
    assert_eq!(
        at_windows.exchange.transcript,
        to_windows.exchange.transcript
    );
    let shown_on_windows = at_windows.shown_here();
    assert_eq!(
        at_mac.typed(&shown_on_windows, NOW).unwrap_err(),
        Failure::WrongNumber
    );
}

fn to_windows_number(middle: &Compared) -> String {
    middle.exchange.number(middle.exchange.side.other())
}

#[test]
fn a_card_changed_after_the_commitment_is_refused() {
    let (a, b, late) = (
        Computer::new(Role::Controls),
        Computer::new(Role::Controls),
        Computer::new(Role::Controls),
    );
    let honest = || {
        let (at_a, _) = start(&a, Side::A);
        let (at_b, from_b) = start(&b, Side::B);
        let (at_a, open_a) = at_a.receive(from_b, NOW).unwrap();
        let (_, open_b) = at_b
            .receive(open_a.commitment(SESSION, Side::A), NOW)
            .unwrap();
        (at_a, open_b)
    };
    let (at_a, mut opening) = honest();
    opening.card = late.card();
    assert_eq!(
        at_a.receive(opening, NOW).unwrap_err(),
        Failure::BrokenCommitment
    );
    let (at_a, mut opening) = honest();
    opening.salt[0] ^= 1;
    assert_eq!(
        at_a.receive(opening, NOW).unwrap_err(),
        Failure::BrokenCommitment
    );
}

#[test]
fn our_own_messages_sent_back_are_refused() {
    let a = Computer::new(Role::Controls);
    let (at_a, from_a) = start(&a, Side::A);
    assert_eq!(at_a.receive(from_a, NOW).unwrap_err(), Failure::Reflected);

    let (at_a, _) = start(&a, Side::A);
    let ours = at_a.ours.clone();
    let (at_a, _) = at_a
        .receive(ours.commitment(SESSION, Side::B), NOW)
        .unwrap();
    assert_eq!(at_a.receive(ours, NOW).unwrap_err(), Failure::Reflected);

    let (at_a, _) = start(&a, Side::A);
    let mut thief = Computer::new(Role::Controls).card();
    thief.confirms = a.card().confirms;
    let (_, from_thief) =
        Committed::start(SESSION, Side::B, thief.clone(), Asks::TheTerminal, NOW).unwrap();
    assert_ne!(from_thief, at_a.ours.commitment(SESSION, Side::A));
    let opening = Opening {
        card: thief,
        salt: [3; 32],
    };
    let (at_a, _) = at_a
        .receive(opening.commitment(SESSION, Side::B), NOW)
        .unwrap();
    assert_eq!(at_a.receive(opening, NOW).unwrap_err(), Failure::Reflected);
}

#[test]
fn a_controller_without_both_keys_and_a_receiver_with_an_order_key_are_refused() {
    let a = Computer::new(Role::Controls);
    let whole = a.card();
    let without_orders = Card {
        orders: None,
        ..whole.clone()
    };
    let without_confirms = Card {
        confirms: None,
        ..whole.clone()
    };
    let receiver_that_orders = Card {
        role: Role::Receives,
        ..whole
    };
    for card in [without_orders, without_confirms, receiver_that_orders] {
        let ours = Committed::start(SESSION, Side::B, card.clone(), Asks::TheTerminal, NOW);
        assert_eq!(ours.unwrap_err(), Failure::BadCard);
        let other = Computer::new(Role::Controls);
        let (at_other, _) = start(&other, Side::A);
        let opening = Opening {
            card,
            salt: [3; 32],
        };
        let commitment = opening.commitment(SESSION, Side::B);
        let (at_other, _) = at_other.receive(commitment, NOW).unwrap();
        assert_eq!(
            at_other.receive(opening, NOW).unwrap_err(),
            Failure::BadCard
        );
    }
}

#[test]
fn two_that_only_receive_have_nothing_to_join() {
    let (a, b) = (Computer::new(Role::Receives), Computer::new(Role::Receives));
    let (at_a, _) = start(&a, Side::A);
    let (at_b, from_b) = start(&b, Side::B);
    let (at_a, open_a) = at_a.receive(from_b, NOW).unwrap();
    let (_, open_b) = at_b
        .receive(open_a.commitment(SESSION, Side::A), NOW)
        .unwrap();
    assert_eq!(
        at_a.receive(open_b, NOW).unwrap_err(),
        Failure::NobodyControls
    );
}

#[test]
fn a_signature_only_counts_for_its_side_its_exchange_and_its_key() {
    let (a, b) = (Computer::new(Role::Controls), Computer::new(Role::Controls));
    let (_, elsewhere) = accepting(&a, &b);
    let from_elsewhere = b.sign(&elsewhere.to_sign());
    let wrong: [Forge; 3] = [
        |_, b, ours, _| b.sign(ours),
        |a, _, _, theirs| a.sign(theirs),
        |_, b, _, theirs| b.identity.sign(theirs.as_bytes()).as_ref().to_vec(),
    ];
    let mut tried: Vec<_> = Vec::new();
    for make in wrong {
        let (at_a, at_b) = accepting(&a, &b);
        let bad = make(&a, &b, &at_a.to_sign(), &at_b.to_sign());
        tried.push((at_a, bad));
    }
    tried.push((accepting(&a, &b).0, from_elsewhere));
    for (at_a, bad) in tried {
        let ours = a.sign(&at_a.to_sign());
        let at_a = at_a.signed(ours, NOW).unwrap();
        assert_eq!(at_a.receive(&bad, NOW).unwrap_err(), Failure::BadSignature);
    }
    let (at_a, _) = accepting(&a, &b);
    let not_ours = b.sign(&at_a.to_sign());
    assert_eq!(
        at_a.signed(not_ours, NOW).unwrap_err(),
        Failure::BadSignature
    );
}

#[test]
fn every_step_ends_after_five_minutes_or_when_the_clock_goes_back() {
    let (a, b) = (Computer::new(Role::Controls), Computer::new(Role::Controls));
    for late in [NOW + LASTS_SECONDS, NOW - 1] {
        let (at_a, _) = start(&a, Side::A);
        let (at_b, from_b) = start(&b, Side::B);
        assert_eq!(at_a.receive(from_b, late).unwrap_err(), Failure::Expired);
        let (at_a, _) = start(&a, Side::A);
        let (at_a, open_a) = at_a.receive(from_b, NOW).unwrap();
        let (_, open_b) = at_b
            .receive(open_a.commitment(SESSION, Side::A), NOW)
            .unwrap();
        assert_eq!(at_a.receive(open_b, late).unwrap_err(), Failure::Expired);
        let (at_a, at_b) = compared(&a, &b);
        let shown = at_b.shown_here();
        assert_eq!(at_a.typed(&shown, late).unwrap_err(), Failure::Expired);
        let (at_a, at_b) = accepting(&a, &b);
        let (ours, theirs) = (a.sign(&at_a.to_sign()), b.sign(&at_b.to_sign()));
        assert_eq!(
            at_b.signed(theirs.clone(), late).unwrap_err(),
            Failure::Expired
        );
        let at_a = at_a.signed(ours, NOW + LASTS_SECONDS - 1).unwrap();
        assert_eq!(at_a.receive(&theirs, late).unwrap_err(), Failure::Expired);
    }
}

#[test]
fn no_key_sits_in_two_places_of_the_two_cards() {
    let (a, b) = (Computer::new(Role::Controls), Computer::new(Role::Controls));
    let mut one_key = b.card();
    one_key.confirms = Some(ConfirmKey::Enclave(point(&b.orders)));
    let ours = Committed::start(SESSION, Side::B, one_key.clone(), Asks::TheTerminal, NOW);
    assert_eq!(ours.unwrap_err(), Failure::BadCard);
    let mut our_confirm = b.card();
    our_confirm.orders = Some(point(&a.confirms));
    let mut our_order = b.card();
    our_order.confirms = Some(ConfirmKey::Enclave(point(&a.orders)));
    let mut our_order_again = b.card();
    our_order_again.orders = Some(point(&a.orders));
    for (card, why) in [
        (one_key, Failure::BadCard),
        (our_confirm, Failure::Reflected),
        (our_order, Failure::Reflected),
        (our_order_again, Failure::Reflected),
    ] {
        let opening = Opening {
            card,
            salt: [3; 32],
        };
        let (at_a, _) = start(&a, Side::A);
        let commitment = opening.commitment(SESSION, Side::B);
        let (at_a, _) = at_a.receive(commitment, NOW).unwrap();
        assert_eq!(at_a.receive(opening, NOW).unwrap_err(), why);
    }
}

#[test]
fn a_kept_proof_stops_checking_when_anything_in_it_changes() {
    let (a, b) = (Computer::new(Role::Controls), Computer::new(Role::Receives));
    let (at_a, at_b) = accepting(&a, &b);
    let (ours, theirs) = (a.sign(&at_a.to_sign()), b.sign(&at_b.to_sign()));
    let proof = at_a
        .signed(ours, NOW)
        .unwrap()
        .receive(&theirs, NOW)
        .unwrap();
    assert_eq!(proof.check(), Ok(()));
    let changes: [fn(&mut Proof); 8] = [
        |it| it.session.0[0] ^= 1,
        |it| it.side = it.side.other(),
        |it| it.ours.salt[0] ^= 1,
        |it| it.theirs.salt[0] ^= 1,
        |it| it.ours.card = Computer::new(Role::Controls).card(),
        |it| it.theirs.card = Computer::new(Role::Receives).card(),
        |it| it.signed_here[0] ^= 1,
        |it| it.signed_there[0] ^= 1,
    ];
    for change in changes {
        let mut touched = proof.clone();
        change(&mut touched);
        assert_eq!(touched.check(), Err(Failure::BadSignature));
    }
}

pub(crate) fn joined(a: &Computer, b: &Computer) -> (Proof, Proof) {
    let (at_a, at_b) = accepting(a, b);
    let (from_a, from_b) = (a.sign(&at_a.to_sign()), b.sign(&at_b.to_sign()));
    let (at_a, at_b) = (
        at_a.signed(from_a.clone(), NOW).unwrap(),
        at_b.signed(from_b.clone(), NOW).unwrap(),
    );
    (
        at_a.receive(&from_b, NOW).unwrap(),
        at_b.receive(&from_a, NOW).unwrap(),
    )
}

impl Proof {
    pub(crate) fn shown_there(&self) -> String {
        self.exchange().unwrap().number(self.side.other())
    }

    pub(crate) fn text_to_vouch(&self, by: MachineId) -> String {
        self.exchange().unwrap().vouch_text(by)
    }
}

pub(crate) fn with_another(real: &Proof, thief: &Computer) -> Proof {
    let theirs = Opening {
        card: thief.card(),
        salt: [9; 32],
    };
    let exchange =
        Exchange::new(real.session, real.side, real.ours.clone(), theirs.clone()).unwrap();
    let text = exchange.text(real.side.other());
    let signed_there = thief.sign(&text);
    assert!(theirs.card.signed(&text, &signed_there));
    Proof {
        theirs,
        signed_there,
        ..real.clone()
    }
}

#[test]
fn where_a_person_confirms_a_card_without_that_key_never_starts() {
    let linux = Computer::new(Role::Receives).card();
    let start = |card: Card, asks| Committed::start(SESSION, Side::A, card, asks, NOW).err();
    assert_eq!(start(linux.clone(), Asks::TheTerminal), None);
    assert_eq!(
        start(linux.clone(), Asks::APerson),
        Some(Failure::NeedsAPerson)
    );
    let confirms = Computer::new(Role::Controls).card().confirms;
    assert_eq!(start(Card { confirms, ..linux }, Asks::APerson), None);
}

#[cfg(unix)]
pub(crate) fn text_from(session: Session, side: Side, ours: Opening, theirs: Opening) -> String {
    let exchange = Exchange::new(session, side, ours, theirs).unwrap();
    exchange.text(side)
}
