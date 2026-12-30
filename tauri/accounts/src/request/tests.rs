use std::net::Ipv4Addr;

use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};

use super::*;

const SERVER: &str = "contas.exemplo";
const HOME: Source = Source::Stranger(IpAddr::V4(Ipv4Addr::LOCALHOST));

struct Computer(Ed25519KeyPair);

impl Computer {
    fn new() -> Self {
        Self(Ed25519KeyPair::generate().unwrap())
    }

    fn identity(&self) -> Identity {
        self.0.public_key().as_ref().try_into().unwrap()
    }

    fn signs(&self, server: &str, action: &str, body: &[u8], nonce: &[u8]) -> Vec<u8> {
        let text = signed_text(server, &self.identity(), action, body, nonce);
        self.0.sign(text.as_bytes()).as_ref().to_vec()
    }
}

fn asks<'a>(from: &Computer, nonce: &'a [u8], signature: &'a [u8]) -> Request<'a> {
    Request {
        from: from.identity(),
        action: "join",
        body: b"{}",
        nonce,
        signature,
    }
}

#[test]
fn a_signed_request_passes_once() {
    let (now, computer) = (Instant::now(), Computer::new());
    let mut counter = Counter::new(SERVER, now).unwrap();
    let nonce = counter.nonce(now).unwrap();
    let signature = computer.signs(SERVER, "join", b"{}", &nonce);
    let request = asks(&computer, &nonce, &signature);
    assert_eq!(counter.accept(&request, HOME, now), Ok(()));
    assert_eq!(counter.accept(&request, HOME, now), Err(Refusal::Repeated));
}

#[test]
fn whatever_changes_after_signing_is_refused() {
    let (now, computer, other) = (Instant::now(), Computer::new(), Computer::new());
    let mut counter = Counter::new(SERVER, now).unwrap();
    let nonce = counter.nonce(now).unwrap();
    let another = counter.nonce(now).unwrap();
    let signature = computer.signs(SERVER, "join", b"{}", &nonce);
    let elsewhere = computer.signs("outro.exemplo", "join", b"{}", &nonce);
    let good = asks(&computer, &nonce, &signature);
    let changed = [
        Request {
            action: "leave",
            ..good
        },
        Request {
            body: b"{ }",
            ..good
        },
        Request {
            from: other.identity(),
            ..good
        },
        Request {
            nonce: &another,
            ..good
        },
        Request {
            signature: &elsewhere,
            ..good
        },
        Request {
            signature: b"",
            ..good
        },
    ];
    for request in changed {
        assert_eq!(
            counter.accept(&request, HOME, now),
            Err(Refusal::BadSignature)
        );
    }
    assert_eq!(
        counter.accept(&good, HOME, now),
        Ok(()),
        "a refusal spends nothing"
    );
}

#[test]
fn a_nonce_lasts_a_minute_and_only_where_it_was_made() {
    let (now, computer) = (Instant::now(), Computer::new());
    let mut counter = Counter::new(SERVER, now).unwrap();
    let nonce = counter.nonce(now).unwrap();
    let signature = computer.signs(SERVER, "join", b"{}", &nonce);
    let request = asks(&computer, &nonce, &signature);
    let late = counter.accept(&request, HOME, now + NONCE_LIFE);
    assert_eq!(late, Err(Refusal::Expired));
    let mut opened_again = Counter::new(SERVER, now).unwrap();
    assert_eq!(
        opened_again.accept(&request, HOME, now),
        Err(Refusal::BadNonce)
    );
    for at in 0..NONCE_BYTES {
        let mut spoiled = nonce;
        spoiled[at] ^= 1;
        let signature = computer.signs(SERVER, "join", b"{}", &spoiled);
        let request = asks(&computer, &spoiled, &signature);
        assert_eq!(counter.accept(&request, HOME, now), Err(Refusal::BadNonce));
    }
    let short = asks(&computer, &nonce[1..], &signature);
    assert_eq!(counter.accept(&short, HOME, now), Err(Refusal::BadNonce));
}

fn sends(counter: &mut Counter, from: Source, at: Instant) -> Result<(), Refusal> {
    let computer = Computer::new();
    let nonce = counter.nonce(at).unwrap();
    let signature = computer.signs(SERVER, "join", b"{}", &nonce);
    counter.accept(&asks(&computer, &nonce, &signature), from, at)
}

#[test]
fn strangers_fill_only_their_own_place() {
    let now = Instant::now();
    let mut counter = Counter::new(SERVER, now).unwrap();
    counter.most = Most {
        known: 1,
        stranger: 2,
        site: 4,
        strangers: 3,
    };
    let from = |last| Source::stranger(IpAddr::V4(Ipv4Addr::new(192, 0, 2, last)));
    let known = |byte| Source::Known([byte; 32]);
    let busy = Err(Refusal::Busy);
    for (source, expected) in [
        (from(1), Ok(())),
        (from(1), Ok(())),
        (from(1), busy),
        (from(2), Ok(())),
        (from(3), busy),
        (known(1), Ok(())),
        (known(1), busy),
        (known(2), Ok(())),
    ] {
        assert_eq!(sends(&mut counter, source, now), expected, "{source:?}");
    }
    assert_eq!(sends(&mut counter, from(1), now + NONCE_LIFE), Ok(()));
}

#[test]
fn one_house_with_many_addresses_counts_as_one() {
    let of = |text: &str| Source::stranger(text.parse().unwrap());
    assert_eq!(of("2001:db8:1:2::1"), of("2001:db8:1:2:ffff::9"));
    assert_ne!(of("2001:db8:1:2::1"), of("2001:db8:1:3::1"));
    assert_eq!(of("::ffff:192.0.2.1"), of("192.0.2.1"));
}

#[test]
fn one_that_became_known_cannot_send_the_same_again() {
    let (now, computer) = (Instant::now(), Computer::new());
    let mut counter = Counter::new(SERVER, now).unwrap();
    let nonce = counter.nonce(now).unwrap();
    let signature = computer.signs(SERVER, "join", b"{}", &nonce);
    let request = asks(&computer, &nonce, &signature);
    assert_eq!(counter.accept(&request, HOME, now), Ok(()));
    let known = Source::Known(computer.identity());
    assert_eq!(counter.accept(&request, known, now), Err(Refusal::Repeated));
}

#[test]
fn many_networks_of_one_place_share_a_ceiling() {
    let now = Instant::now();
    let mut counter = Counter::new(SERVER, now).unwrap();
    counter.most.site = 3;
    let from = |network: u16| {
        let address = Ipv6Addr::new(0x2001, 0xdb8, 1, network, 0, 0, 0, 1);
        Source::stranger(IpAddr::V6(address))
    };
    let sent = [1, 2, 3, 4].map(|network| sends(&mut counter, from(network), now));
    assert_eq!(sent, [Ok(()), Ok(()), Ok(()), Err(Refusal::Busy)]);
    let elsewhere = Source::stranger("2001:db8:2::1".parse().unwrap());
    assert_eq!(sends(&mut counter, elsewhere, now), Ok(()));
}

#[test]
fn no_address_and_no_identity_is_ever_printed() {
    let address = IpAddr::V4(Ipv4Addr::LOCALHOST);
    assert_eq!(format!("{HOME:?} {:?}", Site::of(address)), "Source Site");
    let request = asks(&Computer::new(), b"", b"");
    assert_eq!(format!("{request:?}"), "Request");
}
