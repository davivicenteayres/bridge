use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};

use super::*;

const SERVER: &str = "contas.exemplo";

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
    assert_eq!(counter.accept(&request, now), Ok(()));
    assert_eq!(counter.accept(&request, now), Err(Refusal::Repeated));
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
        assert_eq!(counter.accept(&request, now), Err(Refusal::BadSignature));
    }
    assert_eq!(
        counter.accept(&good, now),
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
    let late = counter.accept(&request, now + NONCE_LIFE);
    assert_eq!(late, Err(Refusal::Expired));
    let mut opened_again = Counter::new(SERVER, now).unwrap();
    assert_eq!(opened_again.accept(&request, now), Err(Refusal::BadNonce));
    for at in 0..NONCE_BYTES {
        let mut spoiled = nonce;
        spoiled[at] ^= 1;
        let signature = computer.signs(SERVER, "join", b"{}", &spoiled);
        let request = asks(&computer, &spoiled, &signature);
        assert_eq!(counter.accept(&request, now), Err(Refusal::BadNonce));
    }
    let short = asks(&computer, &nonce[1..], &signature);
    assert_eq!(counter.accept(&short, now), Err(Refusal::BadNonce));
}

#[test]
fn when_it_is_full_it_refuses_and_never_forgets_a_live_one() {
    let (now, computer) = (Instant::now(), Computer::new());
    let mut counter = Counter::new(SERVER, now).unwrap();
    counter.most_used = 2;
    let mut send = |at: Instant| {
        let nonce = counter.nonce(at).unwrap();
        let signature = computer.signs(SERVER, "join", b"{}", &nonce);
        counter.accept(&asks(&computer, &nonce, &signature), at)
    };
    assert_eq!(
        [send(now), send(now), send(now)],
        [Ok(()), Ok(()), Err(Refusal::Busy)]
    );
    assert_eq!(send(now + NONCE_LIFE), Ok(()));
}
